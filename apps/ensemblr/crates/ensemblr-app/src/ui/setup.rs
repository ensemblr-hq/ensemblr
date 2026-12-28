//! A setup check as the app shows it (phase 15 §1.4, Builder B): its
//! status, its facts, its fixes to copy, open or choose, and Retry. The
//! wizard and Diagnostics (C) and the sidebar footer's popover (B) show
//! checks through [`check_row`]. A Fix is copied, opened or chosen here; an
//! Install or a Sign-in runs only on this computer's Environment, by
//! `ui::fix_controls`' buttons (phase 20 §D), and stays a command to copy
//! on any other.
//!
//! A warning is a neutral pill with words, never amber (the design
//! language, §2.3); a Harness that is optional because another one is
//! ready is dimmed and says what it is in a neutral pill, never red.

use ensemblr_core::HarnessId;
use ensemblr_core::activity::Mark;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::forge::Forge;
use ensemblr_core::setup::{
    Check, CheckId, CheckProblem, CheckState, Fix, FixRun, HarnessProblem, SettingsPane,
    SetupReport,
};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_lang::Msg;
use ensemblr_ui::parts::{Dense as _, command_chip};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, WindowExt as _, h_flex, v_flex,
};

use crate::command::settings::OpenSettingsPane;
use crate::model::fix_row::{self, Plan};
use crate::state::prefs::Prefs;
use crate::strings::settings_rows::forges as forge_words;
use crate::strings::setup as words;
use crate::ui::fix_controls;
use crate::ui::status_mark::status_mark;

/// The opacity of a dimmed check.
pub(crate) const DIMMED: f32 = 0.6;
/// The size of [`newer_mark`]'s icon, in px.
const NEWER_MARK: f32 = 14.;
/// How far [`newer_mark`]'s hover target reaches past its icon on each
/// side, in px: to the floor every control keeps. Less than the gap to the
/// pill, so it covers nothing else.
const NEWER_REACH: f32 = (ensemblr_ui::nested::HIT - NEWER_MARK) / 2.;

pub(crate) use ensemblr_ui::pill::{Tone as PillTone, pill};

/// A check's mark: the finished check, the failed triangle, the working
/// arc while it runs, the idle ring before.
fn mark(state: &CheckState, cx: &App) -> AnyElement {
    let mark = match state {
        CheckState::Passed => Mark::Finished,
        // A warning works: the idle ring, as the footer's rollup shows it.
        CheckState::Warning(_) | CheckState::Pending => Mark::Idle,
        CheckState::Failed(_) => Mark::Failed {
            failure: TurnFailure::Other,
        },
        CheckState::Running => Mark::Working,
    };
    status_mark(mark, cx).into_any_element()
}

/// Returns the quiet "!" that goes just before the pill of `harness`, in
/// `cx`'s theme: its version is newer than any Ensemblr was tested with, and
/// the mark's tooltip and label say what that means (ADR 0228).
pub(crate) fn newer_mark(harness: HarnessId, cx: &App) -> AnyElement {
    let id = SharedString::from(format!("newer-{harness:?}"));
    div()
        .id(id.clone())
        .role(gpui::Role::Image)
        .aria_label(words::NEWER)
        .flex_none()
        .p(px(NEWER_REACH))
        .m(px(-NEWER_REACH))
        .probe(id)
        .child(
            Icon::new(IconName::CircleAlert)
                .size(px(NEWER_MARK))
                .text_color(cx.theme().muted_foreground),
        )
        .tip(words::NEWER)
        .into_any_element()
}

/// Whether `check` is a Harness's probe that failed because its models
/// couldn't be read. Returns the answer.
pub(crate) fn models_unreadable(check: &Check) -> bool {
    matches!(
        check.state,
        CheckState::Failed(CheckProblem::Harness {
            problem: HarnessProblem::ModelsUnreadable
        }) | CheckState::Warning(CheckProblem::Harness {
            problem: HarnessProblem::ModelsUnreadable
        })
    )
}

/// What the line under `check`'s name says: the problem, else its facts,
/// else what passing means. Returns the line.
fn line(check: &Check) -> String {
    match &check.state {
        CheckState::Warning(problem) | CheckState::Failed(problem) => words::problem(problem),
        CheckState::Pending => words::pending(check.id).to_owned(),
        CheckState::Running => String::new(),
        CheckState::Passed if !check.facts.is_empty() => check
            .facts
            .iter()
            .map(words::fact)
            .collect::<Vec<_>>()
            .join(" · "),
        CheckState::Passed => words::passed(check.id),
    }
}

/// A fix's command in a command box, and the step after it.
fn command_block(command: &str, key: &str, cx: &App) -> AnyElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::RUN_THEN_CHECK),
        )
        .child(command_chip(
            SharedString::from(format!("{key}-fix-command")),
            command.to_owned(),
            cx,
        ))
        .into_any_element()
}

/// One block per command `fixes` offers, a GitLab check's one per host, the
/// line over the first saying what to do after. `key` names the row and `cx`
/// gives the theme. Returns the blocks.
fn command_blocks(fixes: &[Fix], key: &str, cx: &App) -> Vec<AnyElement> {
    fixes
        .iter()
        .filter_map(|fix| match fix {
            Fix::Copy { command }
            | Fix::Install { copy: command, .. }
            | Fix::SignIn { copy: command, .. } => Some(command),
            _ => None,
        })
        .enumerate()
        .map(|(n, command)| {
            if n == 0 {
                command_block(command, key, cx)
            } else {
                command_chip(
                    SharedString::from(format!("{key}-fix-command-{n}")),
                    command.clone(),
                    cx,
                )
                .into_any_element()
            }
        })
        .collect()
}

/// The Installs and Sign-ins the daemon runs, as the report the wizard
/// follows says.
pub(crate) fn runs(cx: &App) -> Vec<FixRun> {
    Prefs::get(cx)
        .map(|prefs| prefs.onboarding.read(cx).report().runs.clone())
        .unwrap_or_default()
}

/// One check's row; `dimmed` for a Harness that is optional because another
/// is ready. Only its mark and name dim: its buttons still work, and look it.
/// `own`: the row is for this computer's Environment, where an Install and
/// a Sign-in run by their buttons.
pub(crate) fn check_row(check: &Check, dimmed: bool, own: bool, cx: &App) -> AnyElement {
    row(check, dimmed, true, own, cx)
}

/// [`check_row`] without its own Check again: for a page whose footer
/// checks every row at once, as the wizard's does.
pub(crate) fn check_row_in_step(check: &Check, dimmed: bool, own: bool, cx: &App) -> AnyElement {
    row(check, dimmed, false, own, cx)
}

/// One check's row: its mark, name, state pill, Check again and what to do
/// next. `dimmed` draws a Harness that is optional because another is
/// ready: only its mark and name dim, in the neutral tone. A check that
/// passes, or an optional service left unconnected, keeps a grey mark and
/// never a red one. `own_retry` puts the Check again on the name's line, so
/// the column under it, the command well included, runs the row's full
/// width; a Ready row has nothing to check again for. A Harness whose models
/// couldn't be read still starts with a known model, so its pill and grey
/// mark are quiet, as the footer shows it. `own` is whether the row is for
/// this computer's Environment. Returns the row.
/// `cx` gives the theme.
fn row(check: &Check, dimmed: bool, own_retry: bool, own: bool, cx: &App) -> AnyElement {
    let unreadable = models_unreadable(check);
    let (tone, state) = if unreadable {
        (PillTone::Neutral, words::MODELS_UNREADABLE_STATE.get())
    } else if dimmed {
        (PillTone::Neutral, words::stand_in_state(&check.state))
    } else {
        let tone = match check.state {
            CheckState::Passed => PillTone::Finished,
            _ if crate::model::setup::not_connected(&check.state) => PillTone::Neutral,
            CheckState::Failed(_) => PillTone::Failed,
            _ => PillTone::Neutral,
        };
        (tone, words::state(&check.state))
    };
    let id = check.id;
    h_flex()
        .w_full()
        .items_start()
        .gap_2()
        .px(px(ensemblr_ui::space::CARD))
        .py_2()
        .child(
            div()
                .flex_none()
                .pt(px(4.))
                .when(dimmed, |mark| mark.opacity(DIMMED))
                .child(
                    if dimmed || unreadable || crate::model::setup::not_connected(&check.state) {
                        mark(&CheckState::Pending, cx)
                    } else {
                        mark(&check.state, cx)
                    },
                ),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_2()
                                .when(dimmed, |name| name.opacity(DIMMED))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_body()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(words::name(id)),
                                )
                                .children(match id {
                                    CheckId::Harness(harness)
                                        if crate::model::setup::newer(check) =>
                                    {
                                        Some(newer_mark(harness, cx))
                                    }
                                    _ => None,
                                })
                                .child(pill(tone, state, cx)),
                        )
                        .when(
                            own_retry && (check.state != CheckState::Passed || unreadable),
                            |head| head.children(retry(check)),
                        ),
                )
                .child(what_next(
                    check,
                    None,
                    dimmed.then(|| check.id.forge()).flatten(),
                    own,
                    cx,
                )),
        )
        .into_any_element()
}

/// A check's line under its name, the command a fix offers and the fixes'
/// buttons: what to do about it. `heading` is the pill text of a card whose
/// heading already says the state: a line that only repeats it says nothing
/// more and is left out. An Install or Sign-in started by a button is
/// followed here, and a command to run shows itself with what to do after.
/// `quiet` is the forge a check of its CLI belongs to when nothing uses it:
/// its failure reads "Optional" in place of what the missing CLI breaks, and
/// its fixes stay. `own` is whether the check is for this computer's
/// Environment.
/// Returns them, drawn in `cx`'s theme.
fn what_next(
    check: &Check,
    heading: Option<&str>,
    quiet: Option<Forge>,
    own: bool,
    cx: &App,
) -> gpui::Div {
    let plan = fix_row::plan(check, &runs(cx), own);
    let replaced = fix_controls::replaces_buttons(&plan);
    let failing = matches!(check.state, CheckState::Failed(_) | CheckState::Warning(_));
    let (id, key) = (check.id, format!("{:?}", check.id));
    let line = match quiet {
        Some(forge) if failing => forge_words::optional(forge.name()),
        _ => line(check),
    };
    let repeats = heading.is_some_and(|heading| line.trim_end_matches('.') == heading);
    let beside = matches!(plan, Plan::Offer { .. });
    let buttons: Vec<Button> = if failing {
        check
            .fixes
            .iter()
            .enumerate()
            .filter(|(_, fix)| !is_copy(fix))
            .map(|(n, fix)| fix_button(&key, n, fix, id, beside))
            .collect()
    } else {
        Vec::new()
    };
    let (inline, apart) = if beside {
        (buttons, Vec::new())
    } else {
        (Vec::new(), buttons)
    };
    v_flex()
        .w_full()
        .gap_1()
        .when(!repeats && !line.is_empty(), |column| {
            column.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(line),
            )
        })
        .children(models_unreadable_hint(check, cx))
        .children(fix_controls::controls_with(&plan, &key, inline, cx))
        .when(failing && !replaced, |column| {
            column.children(command_blocks(&check.fixes, &key, cx))
        })
        .when(!apart.is_empty(), |column| {
            column.child(h_flex().flex_wrap().gap_2().pt_0p5().children(apart))
        })
}

/// A Fix that is a command to run by hand: the command box shows it, with
/// its own Copy, so it has no button.
const fn is_copy(fix: &Fix) -> bool {
    matches!(
        fix,
        Fix::Copy { .. } | Fix::Install { .. } | Fix::SignIn { .. }
    )
}

/// A check's Check again, once it has run.
pub(crate) fn retry(check: &Check) -> Option<AnyElement> {
    let id = check.id;
    (!matches!(check.state, CheckState::Pending)).then(|| {
        div()
            .flex_none()
            .child(
                Refresh::new(
                    SharedString::from(format!("retry-{id:?}")),
                    check.state == CheckState::Running,
                )
                .map(|button| button.ghost().dense().tip(words::RETRY))
                .on_click(move |_, _, cx| recheck(id, cx)),
            )
            .into_any_element()
    })
}

/// A Harness whose models couldn't be read: the line on what Check again
/// does, for a row that has the refresh icon at its right. Returns the line
/// about `check` in `cx`'s theme, or None for any other check.
pub(crate) fn models_unreadable_hint(check: &Check, cx: &App) -> Option<AnyElement> {
    models_unreadable(check).then(|| {
        div()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(words::MODELS_UNREADABLE_NEXT)
            .into_any_element()
    })
}

/// A Harness whose models couldn't be read: the line on what Check again
/// does and its labelled button, for a card with no refresh icon of its own.
/// Returns both for `check` in `cx`'s theme, or None for any other check.
pub(crate) fn models_unreadable_recovery(check: &Check, cx: &App) -> Option<AnyElement> {
    let hint = models_unreadable_hint(check, cx)?;
    let id = check.id;
    Some(
        v_flex()
            .gap_1()
            .items_start()
            .child(hint)
            .child(
                Button::new(SharedString::from(format!("retry-{id:?}")))
                    .outline()
                    .dense()
                    .label(words::RETRY)
                    .disabled(check.state == CheckState::Running)
                    .on_click(move |_, _, cx| recheck(id, cx)),
            )
            .into_any_element(),
    )
}

/// Check all again: every check of `checks` runs again, and only those: a
/// section's rows, while another section keeps its own button. It spins
/// while any runs or was asked and hasn't reported, and takes no second
/// click meanwhile.
///
/// # Arguments
///
/// * `checks`: the checks the button covers.
/// * `cx`: the app, for whether a recheck is in flight.
pub(crate) fn check_all(checks: &[&Check], cx: &App) -> AnyElement {
    recheck_button("retry-all", words::CHECK_ALL, checks, cx)
}

/// The Forges section's own Check again: the four forge checks run again,
/// and it spins from the click until they report again, taking no second
/// click meanwhile.
///
/// # Arguments
///
/// * `report`: the setup report, for the forge checks and whether any runs.
/// * `cx`: the app, for whether a recheck is in flight.
pub(crate) fn check_forges(report: &SetupReport, cx: &App) -> AnyElement {
    let forges: Vec<&Check> = report
        .checks
        .iter()
        .filter(|check| check.id.forge().is_some())
        .collect();
    recheck_button("retry-forges", words::RETRY, &forges, cx)
}

/// Returns the Refresh button `id`, saying `tip`, that runs `checks` again.
/// `cx` says whether one of them is already being checked.
fn recheck_button(id: &'static str, tip: Msg, checks: &[&Check], cx: &App) -> AnyElement {
    let ids: Vec<CheckId> = checks.iter().map(|check| check.id).collect();
    let running = checks
        .iter()
        .any(|check| check.state == CheckState::Running)
        || Prefs::get(cx).is_some_and(|prefs| prefs.setup.read(cx).rechecking(&ids));
    Refresh::new(id, running)
        .map(|button| button.ghost().dense().tip(tip))
        .on_click(move |_, _, cx| {
            if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                setup.update(cx, |setup, cx| {
                    if !setup.rechecking(&ids) {
                        setup.recheck(Some(ids.clone()), cx);
                    }
                });
            }
        })
        .into_any_element()
}

/// What to do about `check` without its name, state and Check again: for
/// a card whose heading already says them, its pill reading `heading`.
pub(crate) fn check_recovery(
    check: &Check,
    heading: &str,
    quiet: Option<Forge>,
    own: bool,
    cx: &App,
) -> AnyElement {
    what_next(check, Some(heading), quiet, own, cx).into_any_element()
}

/// What a Harness's Sign-in again shows under its tab's head.
pub(crate) fn sign_in_again(harness: HarnessId, cx: &App) -> Option<AnyElement> {
    sign_in_again_as(harness, false, cx)
}

/// [`sign_in_again`] with its main way the primary button when `primary`:
/// for the start block of a signed-out Session, where it is the one thing
/// to do.
pub(crate) fn sign_in_again_as(harness: HarnessId, primary: bool, cx: &App) -> Option<AnyElement> {
    let plan = fix_row::sign_in_again(harness, &runs(cx))?;
    fix_controls::controls_for(&plan, &format!("again-{harness:?}"), primary, cx)
}

/// The name of the other Environment that holds `workspace`, when it isn't
/// this computer's: where its Harness's sign-in has to happen.
pub(crate) fn environment_elsewhere(
    workspace: ensemblr_core::WorkspaceId,
    cx: &App,
) -> Option<String> {
    let app = crate::ui::chat::timeline::row::app(cx)?;
    let app = app.read(cx);
    let env = app.key(workspace).env;
    app.environment_choices()
        .into_iter()
        .find(|choice| choice.id == env && !choice.own)
        .map(|choice| choice.name)
}

/// `harness`'s sign-in for a Workspace on `environment`: the command to run
/// there, since this computer's Sign in would sign in the wrong Machine.
/// `None` for a Harness with no sign-in of its own.
pub(crate) fn sign_in_on(harness: HarnessId, environment: &str, cx: &App) -> Option<AnyElement> {
    let command = fix_row::sign_in_command(harness)?;
    Some(
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(crate::strings::setup::run_on(environment)),
            )
            .child(command_chip(
                SharedString::from(format!("again-{harness:?}-elsewhere")),
                command.to_owned(),
                cx,
            ))
            .into_any_element(),
    )
}

/// Copies `text` and says so.
pub(crate) fn copy_text(text: &str, window: &mut Window, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    window.push_notification(Notification::info(words::COPIED), cx);
}

/// A fix's button: it copies, opens or asks, and runs nothing. The first is
/// outlined and a later one ghost, unless it stands in a row with the ways
/// to start an Install (`beside`), where every button is outlined alike.
fn fix_button(key: &str, n: usize, fix: &Fix, check: CheckId, beside: bool) -> Button {
    let fix = fix.clone();
    let button = Button::new(SharedString::from(format!("fix-{key}-{n}")))
        .dense()
        .label(words::fix(&fix));
    let button = if n == 0 || beside {
        button.outline()
    } else {
        button.ghost()
    };
    let button = match &fix {
        Fix::OpenUrl { url } => button.tip(Tip::code(url.clone())),
        _ => button,
    };
    button.on_click(move |_, window, cx| apply(&fix, check, window, cx))
}

/// Does what `fix` offers: the clipboard, a page, a pane, a file, a picker.
pub(crate) fn apply(fix: &Fix, check: CheckId, window: &mut Window, cx: &mut App) {
    match fix {
        // An Install or a Sign-in reaches here only where it can't run: on
        // another Environment, where the user takes it.
        Fix::Copy { command }
        | Fix::Install { copy: command, .. }
        | Fix::SignIn { copy: command, .. } => copy_text(command, window, cx),
        Fix::OpenUrl { url } => cx.open_url(url),
        Fix::OpenPane { pane } => {
            window.dispatch_action(Box::new(OpenSettingsPane { pane: *pane }), cx);
        }
        Fix::OpenFile { path } => cx.open_with_system(path),
        Fix::ChooseRoot => window.dispatch_action(
            Box::new(OpenSettingsPane {
                pane: SettingsPane::General,
            }),
            cx,
        ),
        Fix::ChooseExecutable { harness } => choose_executable(*harness, check, cx),
    }
}

/// The setting a Harness's program override lives in (phase 15 Q27).
const fn program_setting(harness: HarnessId) -> Option<SettingId> {
    match harness {
        HarnessId::ClaudeCode => Some(SettingId::ClaudeExecutablePath),
        HarnessId::Codex => Some(SettingId::CodexExecutablePath),
        HarnessId::Pi => Some(SettingId::PiExecutablePath),
        HarnessId::Fake => None,
    }
}

/// Asks for `harness`'s program, writes it as its override through the
/// daemon's one writer, then checks it again.
fn choose_executable(harness: HarnessId, check: CheckId, cx: &mut App) {
    let Some(setting) = program_setting(harness) else {
        return;
    };
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(words::fix(&Fix::ChooseExecutable { harness }).into()),
    });
    cx.spawn(async move |cx| {
        let Some(path) = picked
            .await
            .ok()
            .and_then(Result::ok)
            .flatten()
            .and_then(|paths| paths.into_iter().next())
        else {
            return;
        };
        cx.update(|cx| {
            let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) else {
                return;
            };
            let change = ConfigChange {
                id: setting,
                value: Some(serde_json::Value::String(
                    path.to_string_lossy().into_owned(),
                )),
            };
            setup.update(cx, |setup, cx| {
                setup.patch_then_recheck(vec![change], check, cx);
            });
        });
    })
    .detach();
}

/// Runs `check` again.
fn recheck(check: CheckId, cx: &mut App) {
    if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
        setup.update(cx, |setup, cx| setup.recheck(Some(vec![check]), cx));
    }
}
