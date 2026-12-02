//! The control layer in the window (phase 12, Builder B; design note
//! `docs/plan/ensemblr/design/control-confirmations.md`): the confirmation
//! card, which takes the composer's place in the Workspace an agent's call
//! acts in while the user decides, and what an agent's focus request
//! brings forward (`focus`).
//!
//! The card has the approval card's shape (DL §4.1): the Needs-you
//! diamond, what the agent wants to do, why Ensemblr asks, what the call
//! names in mono, and Decline then Approve. It answers only by its buttons:
//! Escape never takes a decision (DL §4.3). It waits with no timeout, and
//! goes once the daemon says nothing waits.

mod focus;
#[cfg(test)]
mod tests;
mod work_on_issue;
#[cfg(test)]
mod work_on_issue_tests;

use ensemblr_client::{ConfirmationKind, PendingConfirmation, WorkOnIssue};
use ensemblr_core::WorkspaceId;
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex};

use crate::model::chat::TabKey;
use crate::model::control::{Shown, shown};
use crate::state::app::AppState;
use crate::state::control::{Confirmations, Focus};
use crate::state::layout::Layout;
use crate::strings::chat::tabs::label;
use crate::strings::chat::timeline::position;
use crate::strings::control::{self as words, Asker};
use crate::ui::chat::timeline::row;
use crate::ui::status_mark::status_mark;

/// Opens the app's control subscription and brings forward what agents
/// ask for, for as long as the app runs.
pub(crate) fn start(app: &Entity<AppState>, layout: &Entity<Layout>, cx: &mut App) {
    let confirmations = Confirmations::start(app, cx);
    let (app, layout) = (app.clone(), layout.clone());
    cx.subscribe(&confirmations, {
        let app = app.clone();
        move |_, request: &Focus, cx| focus::bring(&app, &layout, request, cx)
    })
    .detach();
    cx.subscribe(&confirmations, move |_, update: &WorkOnIssue, cx| {
        work_on_issue::bring(&app, update, cx);
    })
    .detach();
}

/// Whether a confirmation waits in `workspace`: the chat tabs keep the
/// composer's room for the card instead.
pub(crate) fn waits(workspace: WorkspaceId, cx: &App) -> bool {
    Confirmations::get(cx).is_some_and(|confirmations| {
        confirmations
            .read(cx)
            .pending()
            .iter()
            .any(|held| held.workspace == workspace)
    })
}

/// The card `workspace` shows in its composer's place, if a confirmation
/// waits there.
pub(crate) fn card(app: &Entity<AppState>, workspace: WorkspaceId, cx: &App) -> Option<AnyElement> {
    let confirmations = Confirmations::get(cx)?;
    let state = app.read(cx);
    let front = match state
        .chat()
        .workspaces
        .get(&workspace)
        .and_then(|tabs| tabs.active)
    {
        Some(TabKey::Session(session)) => Some(session),
        _ => None,
    };
    let held = confirmations.read(cx);
    let shown = shown(held.pending(), workspace, front)?;
    let asker = match shown.confirmation.session {
        Some(session) => state
            .store()
            .sessions
            .get(&session)
            .map_or(Asker::UnknownTab, |summary| Asker::Tab(summary.harness)),
        None => Asker::Terminal,
    };
    let from = shown
        .elsewhere
        .then_some(shown.confirmation.session)
        .flatten()
        .map(|session| words::from_tab(label(state.store().sessions.get(&session))));
    let target = state.store().workspace(workspace).and_then(|summary| {
        words::target(
            &shown.confirmation.kind,
            summary.branch.as_str(),
            summary.base.as_ref().map(ensemblr_core::BaseBranch::as_str),
        )
    });
    Some(draw(&confirmations, &shown, asker, (from, target), cx))
}

/// The card for `shown`.
fn draw(
    confirmations: &Entity<Confirmations>,
    shown: &Shown<'_>,
    asker: Asker,
    (from, target): (Option<String>, Option<String>),
    cx: &App,
) -> AnyElement {
    let confirmation = shown.confirmation;
    let held = confirmations.read(cx);
    let (answering, failed) = (held.answering(), held.failed());
    let title = words::title(asker, &confirmation.kind);
    let theme = cx.theme();
    let element = ensemblr_ui::parts::attention_card(cx)
        .id("confirmation")
        .relative()
        .debug_selector(|| "confirmation".to_owned())
        .probe("confirmation")
        .role(gpui::Role::Dialog)
        .aria_label(SharedString::from(title.clone()))
        .w_full()
        .child(
            h_flex()
                .gap_2()
                .child(status_mark(
                    Mark::NeedsYou {
                        why: NeedsYou::Approval,
                    },
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children((shown.of > 1).then(|| {
                    row::tabular(div())
                        .flex_none()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(position(0, shown.of))
                })),
        )
        .child(
            div()
                .text_body()
                .text_color(theme.muted_foreground)
                .child(words::why(&confirmation.kind)),
        )
        .children(words::detail(&confirmation.kind).map(|detail| {
            let step = div().px_3().py_2().rounded_lg().bg(theme.muted);
            // Only an op Ensemblr has no words for is a code; the rest is prose.
            if matches!(confirmation.kind, ConfirmationKind::ControlWrite { .. }) {
                step.font_family(theme.mono_font_family.clone())
                    .text_small()
                    .child(detail)
            } else {
                step.text_body().child(detail)
            }
        }))
        .children(setting_rows(&confirmation.kind, cx))
        // What the action reaches, in the code face: a merge's branches.
        .children(target.map(|target| {
            div()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(theme.muted)
                .font_family(theme.mono_font_family.clone())
                .text_small()
                .child(target)
        }))
        .children(failed.then(|| {
            ensemblr_ui::settings_parts::alert(
                gpui_component::IconName::CircleX,
                ensemblr_ui::theme::hues(cx).failed,
                words::NOT_SENT,
                cx,
            )
        }))
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .children(from),
                )
                .child(button(confirmations, confirmation, false, answering))
                .child(button(confirmations, confirmation, true, answering)),
        );
    Card(element).into_any_element()
}

/// The confirmation card as a tab stop: Tab reaches the card itself, which
/// wears the keyboard ring, then its two answers.
#[derive(IntoElement)]
struct Card(gpui::Stateful<gpui::Div>);

impl gpui::RenderOnce for Card {
    fn render(self, window: &mut gpui::Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state("confirmation-focus", cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let card = self.0.track_focus(&focus);
        ensemblr_ui::focus::ring_when_on(card, &focus, window, cx)
    }
}

/// A settings change's rows on the sunken step: each setting's name, and
/// the value it would take at the right.
fn setting_rows(kind: &ConfirmationKind, cx: &App) -> Option<AnyElement> {
    let rows = words::setting_changes(kind);
    if rows.is_empty() {
        return None;
    }
    let theme = cx.theme();
    Some(
        gpui_component::v_flex()
            .px_3()
            .py_1()
            .rounded_lg()
            .bg(theme.muted)
            .children(rows.into_iter().map(|(label, value)| {
                h_flex()
                    .min_h(px(28.))
                    .gap_3()
                    .text_body()
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(280.))
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(value),
                    )
            }))
            .into_any_element(),
    )
}

/// Allow (the primary) or Deny (outlined).
fn button(
    confirmations: &Entity<Confirmations>,
    confirmation: &PendingConfirmation,
    approve: bool,
    answering: bool,
) -> impl IntoElement {
    let (label, name) = if approve {
        (words::approve(&confirmation.kind), "approve")
    } else {
        (words::DECLINE.get().to_owned(), "decline")
    };
    let id = confirmation.id;
    // The regular size: the card's answers are its point.
    let button = Button::new(SharedString::from(format!("confirmation-{name}-{id}"))).label(label);
    let button = if approve {
        button.primary().loading(answering)
    } else {
        button.outline()
    };
    let confirmations = confirmations.clone();
    let button = button.disabled(answering).on_click(move |_, _, cx| {
        confirmations.update(cx, |confirmations, cx| {
            confirmations.answer(id, approve, cx);
        });
    });
    div()
        .flex_none()
        .debug_selector(move || format!("confirmation-{name}"))
        .child(button)
}
