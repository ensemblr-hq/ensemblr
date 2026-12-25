//! A permission request (the design note's approval card): Concierge's
//! attention card with the diamond, "Claude Code wants to use Bash", which of
//! how many wait, why the Workspace asks, the call's input in mono on the
//! sunken step, and Deny, Allow for this session and Allow. The card answers
//! only by its buttons: Escape never takes a decision (DL §4.3), and a card
//! that appears while the user types must not take a stray Enter.
//!
//! The card is its own cached view: it follows its timeline, and draws again
//! only when what waits changes, never on a streamed delta.

use ensemblr_client::{PendingApproval, SessionDetail};
use ensemblr_core::HarnessId;
use ensemblr_core::activity::NeedsYou;
use ensemblr_core::permission::{ApprovalAnswer, AskReason};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::timeline::NEEDS_YOU_EDGE;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex};

use crate::model::chat::{Slot, slot};
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;
use crate::ui::chat::timeline::row;
use crate::ui::status_mark::status_mark;

#[cfg(test)]
mod tests;

/// The tallest the call's input gets before it scrolls.
const INPUT_MAX: f32 = 120.;

/// The card for the permission requests `timeline`'s Session waits on, one at
/// a time.
pub(crate) struct ApprovalCard {
    app: Entity<AppState>,
    timeline: Entity<SessionTimeline>,
    focus: FocusHandle,
    /// The requests that wait, as the card last saw them.
    waiting: Vec<String>,
    /// The request an answer is on its way for: the card answers one at a
    /// time, and moves on once the daemon says it no longer waits.
    answering: Option<String>,
    /// The last answer didn't reach the daemon.
    failed: bool,
    /// The answer on its way.
    sending: Option<Task<()>>,
    /// Every answer given, for the tests.
    #[cfg(test)]
    sent: Vec<(String, ApprovalAnswer)>,
    _subscription: Subscription,
}

impl ApprovalCard {
    /// The card of `timeline`'s Session, answering through `app`'s client.
    pub(crate) fn new(
        app: Entity<AppState>,
        timeline: Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        row::reach(&app, cx);
        let subscription = cx.observe(&timeline, |card, _, cx| card.follow(cx));
        let mut card = Self {
            app,
            timeline,
            // A tab stop: Tab reaches the card itself, then its answers.
            focus: cx.focus_handle().tab_stop(true),
            waiting: Vec::new(),
            answering: None,
            failed: false,
            sending: None,
            #[cfg(test)]
            sent: Vec::new(),
            _subscription: subscription,
        };
        card.follow(cx);
        card
    }

    /// Keeps up with what waits: draws again only when that changed, so a
    /// streamed delta, which notifies the timeline, costs the card nothing.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let approvals = self
            .timeline
            .read(cx)
            .detail()
            .map_or(&[][..], |detail: &SessionDetail| &detail.approvals);
        if approvals
            .iter()
            .map(|approval| &approval.request)
            .eq(&self.waiting)
        {
            return;
        }
        self.waiting = approvals
            .iter()
            .map(|approval| approval.request.clone())
            .collect();
        if self
            .answering
            .as_ref()
            .is_some_and(|request| !self.waiting.contains(request))
        {
            self.answering = None;
            self.failed = false;
        }
        cx.notify();
    }

    /// The Harness that asks.
    fn agent(&self, cx: &App) -> Option<HarnessId> {
        crate::ui::chat::questions::harness(&self.app, &self.timeline, cx)
    }

    /// Answers `request` with `answer`, unless an answer is already on its
    /// way: one at a time.
    fn answer(&mut self, request: String, answer: ApprovalAnswer, cx: &mut Context<'_, Self>) {
        if self.answering.is_some() {
            return;
        }
        self.answering = Some(request.clone());
        self.failed = false;
        #[cfg(test)]
        self.sent.push((request.clone(), answer));
        let session = self.timeline.read(cx).session();
        let app = self.app.read(cx);
        if let (Some(client), Some(io)) = (app.client_of_session(session).cloned(), app.io()) {
            let running =
                io.run(async move { client.answer_approval(session, request, answer).await });
            self.sending = Some(cx.spawn(async move |card, cx| {
                let outcome = running.await;
                let _gone = card.update(cx, |card, cx| {
                    if !matches!(outcome, Some(Ok(()))) {
                        if let Some(Err(error)) = &outcome {
                            tracing::warn!(%error, "the daemon refused the answer");
                        }
                        // The request still waits: the card offers it again.
                        card.answering = None;
                        card.failed = true;
                    }
                    card.sending = None;
                    cx.notify();
                });
            }));
        } else {
            // Nothing can carry it: the request still waits, and the card
            // says it wasn't sent instead of spinning for ever.
            self.answering = None;
            self.failed = true;
        }
        cx.notify();
    }

    /// The request an answer is on its way for, for the tests.
    #[cfg(test)]
    fn answering(&self) -> Option<&str> {
        self.answering.as_deref()
    }

    /// Every answer given, for the tests.
    #[cfg(test)]
    fn sent(&self) -> &[(String, ApprovalAnswer)] {
        &self.sent
    }

    /// The card for `request`, `index` of `of` waiting.
    fn card(
        &self,
        request: &PendingApproval,
        (index, of): (usize, usize),
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let agent = self.agent(cx);
        let answering = self.answering.is_some();
        let title = words::wants_to_use(agent, &request.tool);
        let theme = cx.theme();
        let card_element = ensemblr_ui::parts::attention_card(cx)
            // Its edge in the accent: the agent needs the user here.
            .border_color(ensemblr_ui::theme::accent(cx).opacity(NEEDS_YOU_EDGE))
            .id("approval")
            .relative()
            .probe("approval")
            .key_context("ApprovalCard")
            // Holds the keyboard as it appears, but Tab goes on to the answers,
            // which wear the ring themselves: one ring, on the one answer.
            .track_focus(&self.focus.clone().tab_stop(false))
            .role(gpui::Role::Dialog)
            .aria_label(SharedString::from(title.clone()))
            .w_full()
            .child(
                h_flex()
                    .gap_2()
                    .child(status_mark(
                        ensemblr_core::activity::Mark::NeedsYou {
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
                    .child(
                        row::tabular(div())
                            .flex_none()
                            .text_small()
                            .text_color(theme.muted_foreground)
                            .child(words::position(index, of)),
                    ),
            )
            .child(
                div()
                    .text_body()
                    .text_color(theme.muted_foreground)
                    .child(words::why(request.reason)),
            )
            .child(
                // The frame stays put around the scroller: the scrollbar
                // wrapper scrolls its element's own background with the text.
                div().rounded_lg().bg(ensemblr_ui::parts::sunken(cx)).child(
                    div()
                        .id("approval-input")
                        .max_h(px(INPUT_MAX))
                        .px_3()
                        .py_2()
                        .font_family(theme.mono_font_family.clone())
                        .text_small()
                        .overflow_y_scrollbar()
                        .child(row::input_text(&request.tool, &request.input)),
                ),
            )
            .children(self.failed.then(|| {
                ensemblr_ui::settings_parts::alert(
                    gpui_component::IconName::CircleX,
                    ensemblr_ui::theme::hues(cx).failed,
                    words::APPROVAL_NOT_SENT,
                    cx,
                )
            }))
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(self.button(request, ApprovalAnswer::Deny, answering, cx))
                    // An Ask first Connector asks every call (ADR 0145): nothing
                    // is kept for the Session.
                    .when(request.reason != AskReason::ConnectorAskFirst, |row| {
                        row.child(self.button(
                            request,
                            ApprovalAnswer::AllowForSession,
                            answering,
                            cx,
                        ))
                    })
                    .child(self.button(request, ApprovalAnswer::Allow, answering, cx)),
            );
        card_element.into_any_element()
    }

    /// One answer's button: Allow is the primary, the others outlined.
    fn button(
        &self,
        request: &PendingApproval,
        answer: ApprovalAnswer,
        answering: bool,
        cx: &mut Context<'_, Self>,
    ) -> impl IntoElement {
        let (label, key) = match answer {
            ApprovalAnswer::Allow => (words::ALLOW, "allow"),
            ApprovalAnswer::AllowForSession => (words::ALLOW_FOR_SESSION, "allow-for-session"),
            ApprovalAnswer::Deny => (words::DENY, "deny"),
        };
        let id = SharedString::from(format!("approval-{key}-{}", request.request));
        let button = Button::new(id.clone()).dense().label(label).probe(id);
        let button = if answer == ApprovalAnswer::Allow {
            button
                .primary()
                .loading(answering && self.answering.is_some())
        } else {
            button.outline()
        };
        let request = request.request.clone();
        button
            .disabled(answering)
            .on_click(cx.listener(move |card, _, _, cx| {
                card.answer(request.clone(), answer, cx);
            }))
    }
}

impl Focusable for ApprovalCard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ApprovalCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let shown = self
            .timeline
            .read(cx)
            .detail()
            .and_then(|detail| match slot(detail) {
                Slot::Approval { index, of } => detail
                    .approvals
                    .get(index)
                    .map(|request| (request.clone(), (index, of))),
                Slot::Composer | Slot::Question => None,
            });
        match shown {
            Some((request, at)) => self.card(&request, at, cx),
            None => gpui::Empty.into_any_element(),
        }
    }
}
