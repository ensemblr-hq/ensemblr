//! [`QuickPanelState`]: the Quick panel's question and the Chat answering
//! it.
//!
//! The first question creates a Chat without opening it in the Main window,
//! follows it and sends the question. Later questions go to the same Chat.
//! Popping out opens the Chat in the Main window.

use concierge_client::Author;
use concierge_core::TaskId;
use gpui::{AppContext as _, Context, Entity, EventEmitter, Subscription};

use crate::model::quick::{Answer, Phase};
use crate::model::timeline::{Item, Timeline};
use crate::state::app::AppState;
use crate::state::task::{Sent, TaskModel};

/// The question reached the Chat's history, so the box it was typed in can
/// be cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Asked;

/// The Chat answering, and what keeps the panel in step with it.
struct Chat {
    model: Entity<TaskModel>,
    _watching: [Subscription; 2],
}

impl Chat {
    /// Keeps the panel in step with `model`.
    fn watch(model: Entity<TaskModel>, cx: &mut Context<'_, QuickPanelState>) -> Self {
        Self {
            _watching: [
                cx.observe(&model, |this, _, cx| this.refresh(cx)),
                cx.subscribe(&model, |_, _, _: &Sent, cx| cx.emit(Asked)),
            ],
            model,
        }
    }
}

/// The Quick panel's view model.
pub(crate) struct QuickPanelState {
    app: Entity<AppState>,
    phase: Phase,
    /// The Chat answering, once it exists.
    chat: Option<Chat>,
    /// The last question, shown above its answer. It stays when it couldn't
    /// be sent, so nothing typed is lost.
    question: Option<String>,
    /// Which of the Chat's questions is being answered, counting from one.
    number: usize,
    answer: Answer,
    /// Why the last question didn't go out, until the next one.
    error: Option<String>,
    /// The first question is waiting for its Chat to be made.
    creating: bool,
}

impl EventEmitter<Asked> for QuickPanelState {}

impl QuickPanelState {
    /// A Quick panel with nothing asked yet.
    pub(crate) fn new(app: Entity<AppState>) -> Self {
        Self {
            app,
            phase: Phase::Idle,
            chat: None,
            question: None,
            number: 0,
            answer: Answer::default(),
            error: None,
            creating: false,
        }
    }

    /// Asks `text`: in a new Chat the first time, in the same Chat after.
    pub(crate) fn submit(&mut self, text: &str, cx: &mut Context<'_, Self>) {
        let text = text.trim();
        if text.is_empty() || self.is_busy(cx) {
            return;
        }
        self.phase = Phase::Asking;
        self.question = Some(text.to_owned());
        self.error = None;
        if let Some(chat) = self.chat.as_ref().map(|chat| chat.model.clone()) {
            self.send(&chat, cx);
        } else {
            self.creating = true;
            let panel = cx.weak_entity();
            // The app waits for the Chat, not this panel: if the panel closes
            // first, the app sends the question itself.
            self.app.update(cx, |app, cx| {
                app.create_chat_detached(
                    text.to_owned(),
                    move |created, cx| {
                        panel
                            .update(cx, |panel, cx| panel.created(created, cx))
                            .is_ok()
                    },
                    cx,
                );
            });
        }
        cx.notify();
    }

    /// Takes in the Chat the first question created, then sends it.
    fn created(&mut self, created: Result<TaskId, String>, cx: &mut Context<'_, Self>) {
        self.creating = false;
        match created {
            Ok(id) => {
                let app = self.app.clone();
                let model = cx.new(|cx| {
                    let mut chat = TaskModel::new(id, app, cx);
                    chat.follow(cx);
                    chat
                });
                self.chat = Some(Chat::watch(model.clone(), cx));
                self.send(&model, cx);
            }
            Err(message) => {
                self.phase = Phase::after_failure(false);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn send(&mut self, chat: &Entity<TaskModel>, cx: &mut Context<'_, Self>) {
        let Some(question) = self.question.clone() else {
            return;
        };
        self.number = questions(chat.read(cx).timeline()) + 1;
        chat.update(cx, |chat, cx| chat.send(question, Vec::new(), cx));
        self.refresh(cx);
    }

    /// Folds the Chat's timeline into the answer.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let Some(chat) = &self.chat else {
            return;
        };
        let chat = chat.model.read(cx);
        self.answer = Answer::to_question(chat.timeline(), self.number);
        self.phase = self.phase.answered(&self.answer);
        if self.phase == Phase::Asking && !chat.is_sending() && chat.error().is_some() {
            self.phase = Phase::after_failure(true);
        }
        cx.notify();
    }

    /// Shows `chat` answering `question` without sending anything, for the
    /// UI snapshots.
    #[cfg(test)]
    pub(crate) fn show(
        &mut self,
        question: &str,
        chat: Entity<TaskModel>,
        cx: &mut Context<'_, Self>,
    ) {
        self.question = Some(question.to_owned());
        self.number = 1;
        self.phase = Phase::Asking;
        self.chat = Some(Chat::watch(chat, cx));
        self.refresh(cx);
    }

    /// Opens the Chat in the Main window, if there is one, and returns it.
    /// The caller shows the Main window and closes the panel.
    pub(crate) fn pop_out(&self, cx: &mut Context<'_, Self>) -> Option<TaskId> {
        let id = self.chat_id(cx)?;
        self.app.update(cx, |app, cx| app.select(Some(id), cx));
        Some(id)
    }

    pub(crate) const fn phase(&self) -> Phase {
        self.phase
    }

    pub(crate) const fn answer(&self) -> &Answer {
        &self.answer
    }

    pub(crate) fn question(&self) -> Option<&str> {
        self.question.as_deref()
    }

    /// Why the last question didn't go out: the panel's own reason, or the
    /// Chat's.
    pub(crate) fn error<'a>(&'a self, cx: &'a gpui::App) -> Option<&'a str> {
        self.error
            .as_deref()
            .or_else(|| self.chat.as_ref()?.model.read(cx).error())
    }

    /// The Chat's model, once it exists.
    pub(crate) fn chat(&self) -> Option<&Entity<TaskModel>> {
        self.chat.as_ref().map(|chat| &chat.model)
    }

    /// The Chat answering, once it exists.
    pub(crate) fn chat_id(&self, cx: &gpui::App) -> Option<TaskId> {
        Some(self.chat.as_ref()?.model.read(cx).id())
    }

    /// Whether a question is still on its way to the Chat.
    pub(crate) fn is_busy(&self, cx: &gpui::App) -> bool {
        self.creating
            || self
                .chat
                .as_ref()
                .is_some_and(|chat| chat.model.read(cx).is_sending())
    }
}

/// How many questions the user has asked in `timeline`.
fn questions(timeline: &Timeline) -> usize {
    timeline
        .items()
        .iter()
        .filter(|item| {
            matches!(
                item,
                Item::Message {
                    author: Author::User,
                    ..
                }
            )
        })
        .count()
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use super::QuickPanelState;
    use crate::model::grants::HELD_BACK;
    use crate::model::quick::Phase;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, NOT_CONNECTED};

    fn panel(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<QuickPanelState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|_| AppState::new(io));
        let panel = cx.new(|_| QuickPanelState::new(app.clone()));
        (app, panel, runtime)
    }

    fn chat_id() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap()
    }

    #[gpui::test]
    fn a_question_without_the_daemon_keeps_its_text_and_says_why(cx: &mut TestAppContext) {
        let (_app, panel, _runtime) = panel(cx);

        panel.update(cx, |panel, cx| {
            panel.submit("What's on my calendar?", cx);
        });
        cx.run_until_parked();

        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.phase(), Phase::Idle);
            assert_eq!(panel.question(), Some("What's on my calendar?"));
            assert_eq!(panel.error(cx), Some(NOT_CONNECTED));
            assert!(!panel.is_busy(cx));
        });
    }

    #[gpui::test]
    fn while_a_session_runs_a_first_question_makes_no_chat_and_says_why(cx: &mut TestAppContext) {
        let (app, panel, _runtime) = panel(cx);
        app.update(cx, |app, cx| {
            app.set_computer_use_session(Some(chat_id()), cx);
        });

        panel.update(cx, |panel, cx| {
            panel.submit("What's on my calendar?", cx);
        });
        cx.run_until_parked();

        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.phase(), Phase::Idle);
            assert_eq!(panel.question(), Some("What's on my calendar?"));
            assert_eq!(panel.error(cx), Some(HELD_BACK));
            assert_eq!(panel.chat_id(cx), None);
        });
        app.read_with(cx, |app, _| assert_eq!(app.error(), None));
    }

    #[gpui::test]
    fn while_another_task_uses_the_computer_a_later_question_stays_unsent(cx: &mut TestAppContext) {
        let (app, panel, _runtime) = panel(cx);
        panel.update(cx, |panel, cx| {
            panel.question = Some("Plan my week".to_owned());
            panel.created(Ok(chat_id()), cx);
        });
        let other = "0190f0e2-6c1e-7b1a-9f00-000000000002".parse().unwrap();
        app.update(cx, |app, cx| app.set_computer_use_session(Some(other), cx));

        panel.update(cx, |panel, cx| panel.submit("And the weekend?", cx));
        cx.run_until_parked();

        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.error(cx), Some(HELD_BACK));
            assert_eq!(panel.question(), Some("And the weekend?"));
            assert_eq!(panel.phase(), Phase::Answering);
        });
    }

    #[gpui::test]
    fn an_empty_question_asks_nothing(cx: &mut TestAppContext) {
        let (_app, panel, _runtime) = panel(cx);

        panel.update(cx, |panel, cx| panel.submit("   \n", cx));

        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.phase(), Phase::Idle);
            assert_eq!(panel.question(), None);
            assert_eq!(panel.error(cx), None);
        });
    }

    #[gpui::test]
    fn the_chat_stays_out_of_the_main_window_until_it_pops_out(cx: &mut TestAppContext) {
        let (app, panel, _runtime) = panel(cx);

        panel.update(cx, |panel, cx| {
            panel.question = Some("Plan my week".to_owned());
            panel.phase = Phase::Asking;
            panel.created(Ok(chat_id()), cx);
        });

        app.read_with(cx, |app, _| assert_eq!(app.selected(), None));
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.chat_id(cx), Some(chat_id()));
            // No daemon took the question, so the panel says so and keeps
            // showing the Chat.
            assert_eq!(panel.error(cx), Some(NOT_CONNECTED));
            assert_eq!(panel.phase(), Phase::Answering);
        });

        let popped = panel.update(cx, |panel, cx| panel.pop_out(cx));

        assert_eq!(popped, Some(chat_id()));
        app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(chat_id())));
    }

    #[gpui::test]
    fn nothing_pops_out_before_there_is_a_chat(cx: &mut TestAppContext) {
        let (app, panel, _runtime) = panel(cx);

        let popped = panel.update(cx, |panel, cx| panel.pop_out(cx));

        assert_eq!(popped, None);
        app.read_with(cx, |app, _| assert_eq!(app.selected(), None));
    }
}
