//! Harness: one card per Harness, with its mark, its status, its version and
//! program, and the fix its check offers. Once
//! one is ready the others are optional, and dimmed. Install and Sign in
//! run by their buttons (`ui::fix_controls`); any other fix shows a
//! command box or opens a page.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{Check, CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem};
use ensemblr_ui::parts::{Dense as _, command_chip};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::parts::{Tone, card, mark, mono, pill};
use crate::model::fix_row::{self, Plan};
use crate::model::onboarding::{harness_checks, optional};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;
use crate::strings::sidebar::harness as harness_name;
use crate::ui::fix_controls;

/// The space between a mark and its name; fixes line up with the name.
const NAME_GAP: f32 = 12.;

/// Returns the cards, one per Harness `onboarding`'s report checks, drawn in
/// `cx`'s theme.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    v_flex()
        .gap_2()
        .children(
            harness_checks(report).into_iter().map(|(harness, check)| {
                harness_card(harness, check, optional(harness, report), cx)
            }),
        )
        .into_any_element()
}

/// `harness`'s card, drawn from its `check` in `cx`'s theme and `dimmed`
/// while another Harness stands in for it. Returns the card.
///
/// A dimmed one says what it is ("Not installed") in a neutral pill, never
/// a vague "Optional". An older version works, and not installed or signed
/// out is a step still to take: neither is a fault, so both stay neutral.
/// A newer version is ready, with its mark before the pill. One too old says
/// which version works, over its Install. Muse Code's says that Meta may
/// train on what a subscription sends.
fn harness_card(harness: HarnessId, check: &Check, dimmed: bool, cx: &App) -> AnyElement {
    let ink = if dimmed {
        cx.theme().muted_foreground
    } else {
        cx.theme().foreground
    };
    let (status, tone) = if dimmed {
        (
            crate::strings::setup::stand_in_state(&check.state),
            Tone::Neutral,
        )
    } else {
        let tone = match &check.state {
            CheckState::Passed => Tone::Good,
            CheckState::Warning(_)
            | CheckState::Failed(CheckProblem::Harness {
                problem:
                    HarnessProblem::NotInstalled
                    | HarnessProblem::NotSignedIn
                    | HarnessProblem::TooOld { .. },
            })
            | CheckState::Pending
            | CheckState::Running => Tone::Neutral,
            CheckState::Failed(_) => Tone::Bad,
        };
        (words::state(&check.state), tone)
    };
    let facts = facts(check, cx);
    let fix = fix_area(harness, check, dimmed, cx).or_else(|| unreadable_row(check, dimmed, cx));
    card(
        ElementId::from(SharedString::from(format!("harness-{harness:?}"))),
        false,
        cx,
    )
    .child(
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap(gpui::px(NAME_GAP))
                    .child(mark(harness, ink))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink)
                                    .child(harness_name(harness)),
                            )
                            .child(facts),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_2()
                            .children(
                                crate::model::setup::newer(check)
                                    .then(|| crate::ui::setup::newer_mark(harness, cx)),
                            )
                            .child(pill(status, tone, cx)),
                    ),
            )
            .children(
                (!dimmed)
                    .then(|| too_old(check))
                    .flatten()
                    .map(|line| under_name(ensemblr_ui::settings_parts::note(line, cx))),
            )
            .children(fix)
            .children(
                (!dimmed && harness == HarnessId::Muse).then(|| {
                    under_name(ensemblr_ui::settings_parts::note(words::MUSE_TRAINING, cx))
                }),
            ),
    )
    .into_any_element()
}

/// `content` lined up under a card's name. Returns the line.
fn under_name(content: impl gpui::IntoElement) -> gpui::Div {
    div()
        .pl(gpui::px(super::parts::MARK + NAME_GAP))
        .child(content)
}

/// Returns which version `check`'s Harness needs, when it is too old to run.
fn too_old(check: &Check) -> Option<String> {
    match &check.state {
        CheckState::Failed(CheckProblem::Harness {
            problem: problem @ HarnessProblem::TooOld { .. },
        }) => Some(crate::strings::setup::harness_problem(problem)),
        _ => None,
    }
}

/// What the card offers or shows of an Install or a Sign-in: its buttons or
/// its run, else the first fix to copy or open. A run shows on a dimmed
/// card too, as the user started it.
fn fix_area(harness: HarnessId, check: &Check, dimmed: bool, cx: &App) -> Option<AnyElement> {
    let plan = fix_row::plan(check, &crate::ui::setup::runs(cx), true);
    let key = format!("harness-{harness:?}");
    let indent = gpui::px(super::parts::MARK + NAME_GAP);
    if let Some(controls) = fix_controls::controls(&plan, &key, cx)
        && (matches!(plan, Plan::Run { .. }) || (!dimmed && !check.state.passes()))
    {
        return Some(div().pl(indent).child(controls).into_any_element());
    }
    (!dimmed && !check.state.passes())
        .then(|| check.fixes.first().map(|fix| fix_row(harness, fix, cx)))
        .flatten()
}

/// The card of a Harness whose models couldn't be read: the sentence, what
/// Check again does and its button, with no Details (the cause is in the
/// daemon's log).
fn unreadable_row(check: &Check, dimmed: bool, cx: &App) -> Option<AnyElement> {
    let recovery = crate::ui::setup::models_unreadable_recovery(check, cx)?;
    (!dimmed).then(|| {
        v_flex()
            .pl(gpui::px(super::parts::MARK + NAME_GAP))
            .gap_1()
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(crate::strings::setup::MODELS_UNREADABLE),
            )
            .child(recovery)
            .into_any_element()
    })
}

/// What `check` found, in `cx`'s theme: the version and the program in the
/// mono face, or that there is none. A long path truncates, and its tooltip
/// holds the whole of it. Returns the line.
fn facts(check: &Check, cx: &App) -> AnyElement {
    let version = check.facts.iter().find_map(|fact| match fact {
        Fact::Version(version) | Fact::NewerVersion(version) => Some(version.clone()),
        _ => None,
    });
    let program = check.facts.iter().find_map(|fact| match fact {
        Fact::Program(path) => Some(path.display().to_string()),
        _ => None,
    });
    let account = fix_row::account(check).map(str::to_owned);
    let muted = cx.theme().muted_foreground;
    let missing = matches!(
        check.state,
        CheckState::Failed(CheckProblem::Harness {
            problem: HarnessProblem::NotInstalled
        })
    );
    match (version, program) {
        (None, None) if missing => div()
            .text_small()
            .text_color(muted)
            .child(words::NO_PROGRAM)
            .into_any_element(),
        (None, None) => div().into_any_element(),
        (version, program) => h_flex()
            .gap_2()
            .min_w_0()
            .text_color(muted)
            .children(version.map(|version| mono(version, cx).flex_none()))
            .children(account.map(|account| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_small()
                    .child(crate::strings::fixes::signed_in_as(&account))
            }))
            .children(program.map(|program| {
                mono(program.clone(), cx)
                    .id(SharedString::from(format!("program-{:?}", check.id)))
                    .tip(Tip::code(program))
            }))
            .into_any_element(),
    }
}

/// The row for `harness`'s `fix`: a command to run in a command box, or a
/// button that opens a page or a Settings pane, lined up under the name. The
/// button does the fix where every fix is done, as the setup rollup does.
/// `cx` reads the theme.
fn fix_row(harness: HarnessId, fix: &Fix, cx: &App) -> AnyElement {
    let indent = gpui::px(super::parts::MARK + NAME_GAP);
    if let Fix::Copy { command } = fix {
        return div()
            .pl(indent)
            .child(command_chip(
                ElementId::from(SharedString::from(format!("fix-{harness:?}"))),
                command.clone(),
                cx,
            ))
            .into_any_element();
    }
    let applied = fix.clone();
    let button = Button::new(ElementId::from(SharedString::from(format!(
        "fix-{harness:?}"
    ))))
    .outline()
    .dense()
    .label(words::fix(fix))
    .on_click(move |_, window, cx| {
        crate::ui::setup::apply(&applied, CheckId::Harness(harness), window, cx);
    });
    h_flex().pl(indent).child(button).into_any_element()
}
