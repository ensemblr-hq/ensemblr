//! The cards that take the composer's place while the agent waits for the
//! user (phase 8, Builder B; DL §4.1; the plan's §1.3): a permission
//! request, one at a time ("1 of 3"), with Allow, Allow for this session
//! and Deny; and Questions, with Concierge's keys (digits pick, ↑/↓ move,
//! Space toggles, ↵ goes on and finally sends, ←/→/⇥ step, N notes, Esc
//! twice declines, ⌘↵ submits). The draft stays in `AppState`. Phase 12
//! reuses the question card. Its own private views go in `attention/`.
//!
//! The card is its own cached view: it follows its timeline, and draws
//! again only when what waits changes, never on a streamed delta.

mod approval;
mod question;
#[cfg(test)]
mod tests;

use ensemblr_client::{QuestionAnswer, SessionDetail};
use ensemblr_core::HarnessId;
use ensemblr_core::permission::ApprovalAnswer;
use ensemblr_ui::language::FollowsLanguage as _;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, Render,
    Subscription, Task, Window,
};
use gpui_component::input::{InputEvent, InputState};

use crate::model::chat::{Slot, slot};
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;
use crate::ui::chat::timeline::row;
use question::form::{Answers as _, QuestionForm, Step};

/// What the card answers with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    /// A permission request's answer.
    Approval(ApprovalAnswer),
    /// The Questions' answers, or a decline.
    Questions(QuestionAnswer),
}

/// What waits, as the card last saw it: the permission requests' ids and
/// the Questions' id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Waiting {
    approvals: Vec<String>,
    question: Option<String>,
}

impl Waiting {
    fn of(detail: Option<&SessionDetail>) -> Self {
        detail.map_or_else(Self::default, |detail| Self {
            approvals: detail
                .approvals
                .iter()
                .map(|approval| approval.request.clone())
                .collect(),
            question: detail
                .questions
                .first()
                .map(|question| question.request.clone()),
        })
    }

    fn contains(&self, request: &str) -> bool {
        self.approvals.iter().any(|waiting| waiting == request)
            || self.question.as_deref() == Some(request)
    }
}

/// The card for what `timeline`'s Session waits on.
pub(crate) struct AttentionCard {
    app: Entity<AppState>,
    timeline: Entity<SessionTimeline>,
    focus: FocusHandle,
    waiting: Waiting,
    /// The request an answer is on its way for: the card answers one at a
    /// time, and moves on once the daemon says it no longer waits.
    answering: Option<String>,
    /// The last answer didn't reach the daemon.
    failed: bool,
    /// The open Questions, as answered so far.
    form: Option<QuestionForm>,
    /// The field under "Something else" and the note's, made on the first
    /// draw (a field needs the window).
    other: Option<Entity<InputState>>,
    notes: Option<Entity<InputState>>,
    /// The request and Question the fields hold the text of.
    filled: Option<(String, usize)>,
    /// Set by a first Esc; a second Esc while it runs declines.
    armed: Option<Task<()>>,
    /// The answer on its way.
    sending: Option<Task<()>>,
    /// Every answer given, for the tests.
    #[cfg(test)]
    sent: Vec<(String, Answer)>,
    subscriptions: Vec<Subscription>,
}

impl AttentionCard {
    /// The card of `timeline`'s Session, answering through `app`'s client.
    pub(crate) fn new(
        app: Entity<AppState>,
        timeline: Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        row::reach(&app, cx);
        let subscriptions = vec![cx.observe(&timeline, |card, _, cx| card.follow(cx))];
        let mut card = Self {
            app,
            timeline,
            // A tab stop: Tab reaches the card itself, then its answers.
            focus: cx.focus_handle().tab_stop(true),
            waiting: Waiting::default(),
            answering: None,
            failed: false,
            form: None,
            other: None,
            notes: None,
            filled: None,
            armed: None,
            sending: None,
            #[cfg(test)]
            sent: Vec::new(),
            subscriptions,
        };
        card.follow(cx);
        card
    }

    /// Keeps up with what waits: draws again only when that changed, so a
    /// streamed delta, which notifies the timeline, costs the card nothing.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let detail = self.timeline.read(cx).detail();
        let waiting = Waiting::of(detail);
        if waiting == self.waiting {
            return;
        }
        if self.form.as_ref().map(QuestionForm::request) != waiting.question.as_deref() {
            self.form = detail
                .and_then(|detail| detail.questions.first())
                .map(question::form::form);
            self.armed = None;
        }
        if self
            .answering
            .as_deref()
            .is_some_and(|request| !waiting.contains(request))
        {
            self.answering = None;
            self.failed = false;
        }
        self.waiting = waiting;
        cx.notify();
    }

    /// The Harness that asks.
    fn agent(&self, cx: &App) -> Option<HarnessId> {
        let session = self.timeline.read(cx).session();
        self.timeline
            .read(cx)
            .summary()
            .map(|summary| summary.harness)
            .or_else(|| {
                self.app
                    .read(cx)
                    .store()
                    .sessions
                    .get(&session)
                    .map(|summary| summary.harness)
            })
    }

    /// Answers `request` with `answer`, unless an answer is already on its
    /// way: one at a time.
    fn answer(&mut self, request: String, answer: Answer, cx: &mut Context<'_, Self>) {
        if self.answering.is_some() {
            return;
        }
        self.answering = Some(request.clone());
        self.failed = false;
        self.armed = None;
        #[cfg(test)]
        self.sent.push((request.clone(), answer.clone()));
        let session = self.timeline.read(cx).session();
        let app = self.app.read(cx);
        if let (Some(client), Some(io)) = (app.client_of_session(session).cloned(), app.io()) {
            let running = io.run(async move {
                match answer {
                    Answer::Approval(answer) => {
                        client.answer_approval(session, request, answer).await
                    }
                    Answer::Questions(answer) => {
                        client.answer_question(session, request, answer).await
                    }
                }
            });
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

    /// Changes the open Questions' answers with `change`.
    fn edit(&mut self, change: impl FnOnce(&mut QuestionForm), cx: &mut Context<'_, Self>) {
        if let Some(form) = &mut self.form {
            change(form);
            cx.notify();
        }
    }

    /// Enter on the Questions: goes on, and sends from the last step.
    fn confirm(&mut self, cx: &mut Context<'_, Self>) {
        let Some(form) = &mut self.form else {
            return;
        };
        if form.confirm() == question::form::Confirmed::Send {
            self.submit(cx);
        } else {
            cx.notify();
        }
    }

    /// Sends the Questions' answers as they stand (⌘↵, or Enter at the end).
    fn submit(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(form) = &self.form {
            let request = form.request().to_owned();
            let answers = form.answer();
            self.answer(request, Answer::Questions(answers), cx);
        }
    }

    /// Declines the Questions.
    fn decline(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(form) = &self.form {
            let request = form.request().to_owned();
            self.answer(request, Answer::Questions(QuestionAnswer::Decline), cx);
        }
    }

    /// Makes the two fields on the first draw, and fills them with the
    /// open Question's text when another opens.
    fn fields(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.other.is_none() {
            let agent = self.agent(cx);
            let other = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder_following(window, cx, || words::SOMETHING_ELSE)
            });
            let notes = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder_following(window, cx, move || words::note_for(agent))
            });
            self.subscriptions.extend([
                cx.subscribe(&other, |card, other, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = other.read(cx).value().to_string();
                        card.edit(|form| form.set_other(&text), cx);
                    }
                }),
                cx.subscribe(&notes, |card, notes, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = notes.read(cx).value().to_string();
                        card.edit(|form| form.set_notes(&text), cx);
                    }
                }),
            ]);
            self.other = Some(other);
            self.notes = Some(notes);
        }
        let open = self.form.as_ref().and_then(|form| match form.step() {
            Step::Question(index) => Some((form.request().to_owned(), index)),
            Step::Review => None,
        });
        if let Some(open) = open
            && self.filled.as_ref() != Some(&open)
        {
            let draft = self
                .form
                .as_ref()
                .and_then(|form| form.draft(open.1))
                .cloned();
            let (other, notes) = draft.map_or_else(Default::default, |draft| {
                (draft.other().to_owned(), draft.notes().to_owned())
            });
            if let Some(field) = &self.other {
                field.update(cx, |field, cx| field.set_value(other, window, cx));
            }
            if let Some(field) = &self.notes {
                field.update(cx, |field, cx| field.set_value(notes, window, cx));
            }
            self.filled = Some(open);
        }
    }

    /// Answers the open Questions part of the way for a snapshot: presses
    /// `numbers` in turn, writes `note` on the Question the card ends on,
    /// and gives the card the keyboard.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn scene(
        &mut self,
        numbers: &[usize],
        note: Option<&str>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(form) = &mut self.form {
            for number in numbers {
                form.press_number(*number);
            }
            if let Some(note) = note {
                form.open_note();
                form.set_notes(note);
            }
        }
        self.filled = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The request an answer is on its way for, for the tests.
    #[cfg(test)]
    pub(crate) fn answering(&self) -> Option<&str> {
        self.answering.as_deref()
    }

    /// Every answer given, for the tests.
    #[cfg(test)]
    pub(crate) fn sent(&self) -> &[(String, Answer)] {
        &self.sent
    }
}

impl Focusable for AttentionCard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for AttentionCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(detail) = self.timeline.read(cx).detail().cloned() else {
            return gpui::Empty.into_any_element();
        };
        match slot(&detail) {
            Slot::Composer => gpui::Empty.into_any_element(),
            Slot::Approval { index, of } => match detail.approvals.get(index) {
                Some(request) => approval::card(self, request, (index, of), window, cx),
                None => gpui::Empty.into_any_element(),
            },
            Slot::Question => {
                self.fields(window, cx);
                question::card(self, window, cx)
            }
        }
    }
}
