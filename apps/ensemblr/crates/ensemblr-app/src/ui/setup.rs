//! A setup check as the app shows it (phase 15 §1.4, Builder B): its
//! status, its facts, its fixes to copy, open or choose, and Retry. The
//! wizard and Diagnostics (C) and the sidebar footer's popover (B) show
//! checks through [`check_row`]; the app never runs a fix itself.
//!
//! A warning is a neutral pill with words, never amber (the design
//! language, §2.3); a Harness that is optional because another one is
//! ready is dimmed and says Optional, never red.

use ensemblr_core::HarnessId;
use ensemblr_core::activity::Mark;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::setup::{Check, CheckId, CheckState, Fix, SettingsPane};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, FontWeight, IntoElement, ParentElement as _, PathPromptOptions,
    SharedString, Styled as _, Window, div, px, rgb,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};

use crate::command::settings::OpenSettingsPane;
use crate::state::prefs::Prefs;
use crate::strings::setup as words;
use crate::ui::status_mark::status_mark;

/// The opacity of a dimmed check.
const DIMMED: f32 = 0.6;

/// How a pill is tinted (the design language, §2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PillTone {
    /// Passed.
    Finished,
    /// Failed.
    Failed,
    /// Anything else: running, pending, a warning, optional.
    Neutral,
}

/// A status pill: 20 tall, 12/500, tinted.
pub(crate) fn pill(tone: PillTone, text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let dark = cx.theme().is_dark();
    let (fill, ink) = match (tone, dark) {
        (PillTone::Finished, false) => (rgb(0x00e7_efe8).into(), rgb(0x0025_6b33).into()),
        (PillTone::Finished, true) => (rgb(0x0024_3427).into(), rgb(0x0052_bd72).into()),
        (PillTone::Failed, false) => (rgb(0x00f6_e6e6).into(), rgb(0x00b3_202a).into()),
        (PillTone::Failed, true) => (rgb(0x003d_2626).into(), rgb(0x00ff_7a83).into()),
        (PillTone::Neutral, false) => (rgb(0x00ef_eeed).into(), cx.theme().muted_foreground),
        (PillTone::Neutral, true) => (rgb(0x002b_2a29).into(), cx.theme().muted_foreground),
    };
    let fill: gpui::Hsla = fill;
    div()
        .flex_none()
        .h(px(20.))
        .px_2()
        .flex()
        .items_center()
        .rounded_full()
        .bg(fill)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(text.into())
}

/// A check's mark: the finished check, the failed triangle, the working
/// arc while it runs, the idle ring before.
fn mark(state: &CheckState, cx: &App) -> AnyElement {
    let mark = match state {
        CheckState::Passed | CheckState::Warning(_) => Mark::Finished,
        CheckState::Failed(_) => Mark::Failed {
            failure: TurnFailure::Other,
        },
        CheckState::Running => Mark::Working,
        CheckState::Pending => Mark::Idle,
    };
    status_mark(mark, cx).into_any_element()
}

/// What the line under a check's name says: the problem, else its facts,
/// else what passing means.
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
        CheckState::Passed => words::passed(check.id).to_owned(),
    }
}

/// One check's row; `dimmed` for a Harness that is optional because another
/// is ready.
pub(crate) fn check_row(check: &Check, dimmed: bool, cx: &App) -> AnyElement {
    let (tone, state) = if dimmed {
        (PillTone::Neutral, words::OPTIONAL)
    } else {
        let tone = match check.state {
            CheckState::Passed => PillTone::Finished,
            CheckState::Failed(_) => PillTone::Failed,
            _ => PillTone::Neutral,
        };
        (tone, words::state(&check.state))
    };
    let muted = cx.theme().muted_foreground;
    let failing = matches!(check.state, CheckState::Failed(_) | CheckState::Warning(_));
    let id = check.id;
    let key = format!("{id:?}");
    h_flex()
        .w_full()
        .items_start()
        .gap_2p5()
        .py_2()
        .when(dimmed, |row| row.opacity(DIMMED))
        .child(div().flex_none().pt(px(4.)).child(if dimmed {
            // An optional Harness's mark stays grey, never red.
            mark(&CheckState::Pending, cx)
        } else {
            mark(&check.state, cx)
        }))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(words::name(id)),
                        )
                        .child(pill(tone, state, cx)),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .text_color(muted)
                        .child(line(check)),
                )
                .when(failing && !check.fixes.is_empty(), |column| {
                    column.child(
                        h_flex().flex_wrap().gap_1p5().pt_0p5().children(
                            check
                                .fixes
                                .iter()
                                .enumerate()
                                .map(|(n, fix)| fix_button(&key, n, fix, id)),
                        ),
                    )
                }),
        )
        .when(!matches!(check.state, CheckState::Pending), |row| {
            row.child(
                div().flex_none().child(
                    Button::new(SharedString::from(format!("retry-{key}")))
                        .ghost()
                        .small()
                        .label(words::RETRY)
                        .loading(check.state == CheckState::Running)
                        .on_click(move |_, _, cx| recheck(id, cx)),
                ),
            )
        })
        .into_any_element()
}

/// A fix's button: it copies, opens or asks, and runs nothing.
fn fix_button(key: &str, n: usize, fix: &Fix, check: CheckId) -> Button {
    let fix = fix.clone();
    let button = Button::new(SharedString::from(format!("fix-{key}-{n}")))
        .small()
        .label(words::fix(&fix));
    let button = if n == 0 {
        button.outline()
    } else {
        button.ghost()
    };
    let button = match &fix {
        Fix::Copy { command } => button.tip(Tip::code(command.clone())),
        Fix::OpenUrl { url } => button.tip(Tip::code(url.clone())),
        _ => button,
    };
    button.on_click(move |_, window, cx| apply(&fix, check, window, cx))
}

/// Does what `fix` offers: the clipboard, a page, a pane, a file, a picker.
fn apply(fix: &Fix, check: CheckId, window: &mut Window, cx: &mut App) {
    match fix {
        Fix::Copy { command } => {
            cx.write_to_clipboard(ClipboardItem::new_string(command.clone()));
            window.push_notification(Notification::info(words::COPIED), cx);
        }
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
