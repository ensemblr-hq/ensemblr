//! Harness: one card each for Claude Code, Codex and Pi, with its mark,
//! its status, its version and program, and the fix its check offers. Once
//! one is ready the others are optional, and dimmed. The app never runs a
//! fix itself: it copies the command or opens the page.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{Check, CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::parts::{Tone, card, mark, mono, pill};
use crate::model::onboarding::{harness_checks, optional};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;
use crate::strings::sidebar::harness as harness_name;

/// The space between a mark and its name; fixes line up with the name.
const NAME_GAP: f32 = 12.;

/// The three cards.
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

/// One Harness's card.
fn harness_card(harness: HarnessId, check: &Check, dimmed: bool, cx: &App) -> AnyElement {
    let ink = if dimmed {
        cx.theme().muted_foreground
    } else {
        cx.theme().foreground
    };
    // A Harness another one stands in for says what it is ("Not
    // installed"), neutral and dimmed, never a vague "Optional".
    let (status, tone) = if dimmed {
        (
            crate::strings::setup::stand_in_state(&check.state),
            Tone::Neutral,
        )
    } else {
        let tone = match &check.state {
            CheckState::Passed => Tone::Good,
            // An untested version works; not installed or signed out is a
            // step still to take. Neither is a fault.
            CheckState::Warning(_)
            | CheckState::Failed(CheckProblem::Harness {
                problem: HarnessProblem::NotInstalled | HarnessProblem::NotSignedIn,
            })
            | CheckState::Pending
            | CheckState::Running => Tone::Neutral,
            CheckState::Failed(_) => Tone::Bad,
        };
        (words::state(&check.state), tone)
    };
    let facts = facts(check, cx);
    let fix = (!dimmed && !check.state.passes())
        .then(|| check.fixes.first().map(|fix| fix_row(harness, fix, cx)))
        .flatten();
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
                    .child(pill(status, tone, cx)),
            )
            .children(fix),
    )
    .into_any_element()
}

/// The version and the program, in the mono face, or that there is none.
fn facts(check: &Check, cx: &App) -> AnyElement {
    let version = check.facts.iter().find_map(|fact| match fact {
        Fact::Version(version) => Some(version.clone()),
        _ => None,
    });
    let program = check.facts.iter().find_map(|fact| match fact {
        Fact::Program(path) => Some(path.display().to_string()),
        _ => None,
    });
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
            // A long path truncates; its tooltip holds the whole of it.
            .children(program.map(|program| {
                mono(program.clone(), cx)
                    .id(SharedString::from(format!("program-{:?}", check.id)))
                    .tip(Tip::code(program))
            }))
            .into_any_element(),
    }
}

/// The fix: a command to run with Copy, or a button that opens a page or a
/// Settings pane.
fn fix_row(harness: HarnessId, fix: &Fix, cx: &App) -> AnyElement {
    let id = ElementId::from(SharedString::from(format!("fix-{harness:?}")));
    let applied = fix.clone();
    // The one place every fix is done, as the setup rollup does it.
    let button = Button::new(id)
        .outline()
        .dense()
        .label(words::fix(fix))
        .on_click(move |_, window, cx| {
            crate::ui::setup::apply(&applied, CheckId::Harness(harness), window, cx);
        });
    match fix {
        Fix::Copy { command } => h_flex()
            .gap_2()
            .pl(gpui::px(super::parts::MARK + NAME_GAP))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(cx.theme().muted)
                    .child(mono(command.clone(), cx)),
            )
            .child(button)
            .into_any_element(),
        _ => row_with(button),
    }
}

/// `button` alone, lined up under the name.
fn row_with(button: Button) -> AnyElement {
    h_flex()
        .pl(gpui::px(super::parts::MARK + NAME_GAP))
        .child(button)
        .into_any_element()
}
