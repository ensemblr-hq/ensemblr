//! Harness: one card each for Claude Code, Codex and Pi, with its mark,
//! its status, its version and program, and the fix its check offers. Once
//! one is ready the others are optional, and dimmed. The app never runs a
//! fix itself: it copies the command or opens the page.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{Check, CheckProblem, CheckState, Fact, Fix, HarnessProblem};
use gpui::{
    Action as _, AnyElement, App, ClipboardItem, ElementId, FontWeight, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use super::parts::{Tone, card, mark, mono, pill};
use crate::command::settings::OpenSettingsPane;
use crate::model::onboarding::{harness_checks, optional};
use crate::model::settings::Pane;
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
    let (status, tone) = if dimmed {
        (words::OPTIONAL, Tone::Neutral)
    } else {
        let tone = match &check.state {
            CheckState::Passed | CheckState::Warning(_) => Tone::Good,
            // Not installed or signed out is a step still to take, not a fault.
            CheckState::Failed(CheckProblem::Harness {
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
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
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
            .text_xs()
            .text_color(muted)
            .child(words::NO_PROGRAM)
            .into_any_element(),
        (None, None) => div().into_any_element(),
        (version, program) => h_flex()
            .gap_2()
            .min_w_0()
            .text_color(muted)
            .children(version.map(|version| mono(version, cx).flex_none()))
            .children(program.map(|program| mono(program, cx)))
            .into_any_element(),
    }
}

/// The fix: a command to run with Copy, or a button that opens a page or a
/// Settings pane.
fn fix_row(harness: HarnessId, fix: &Fix, cx: &App) -> AnyElement {
    let id = ElementId::from(SharedString::from(format!("fix-{harness:?}")));
    let button = Button::new(id).outline().small().label(words::fix(fix));
    match fix {
        Fix::Copy { command } => {
            let copied = command.clone();
            h_flex()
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
                .child(button.on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                }))
                .into_any_element()
        }
        Fix::OpenUrl { url } => {
            let url = url.clone();
            row_with(button.on_click(move |_, _, cx| cx.open_url(&url)))
        }
        Fix::OpenPane { .. }
        | Fix::ChooseExecutable { .. }
        | Fix::ChooseRoot
        | Fix::OpenFile { .. } => row_with(button.on_click(|_, window, cx| {
            window.dispatch_action(
                OpenSettingsPane {
                    pane: Pane::Harnesses,
                }
                .boxed_clone(),
                cx,
            );
        })),
    }
}

/// `button` alone, lined up under the name.
fn row_with(button: Button) -> AnyElement {
    h_flex()
        .pl(gpui::px(super::parts::MARK + NAME_GAP))
        .child(button)
        .into_any_element()
}
