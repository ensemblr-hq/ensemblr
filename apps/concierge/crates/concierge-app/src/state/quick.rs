//! [`QuickPanelState`]: the Quick panel's question and the Chat answering
//! it.
//!
//! The first question creates a Chat without opening it in the Main window,
//! follows it and sends the question. Later questions go to the same Chat.
//! Popping out opens the Chat in the Main window.
//!
//! Files dropped or pasted on the panel go with the next question as its
//! Attachments, as they do in the Main window's composer.
//!
//! What the box holds is a draft, saved in the app after every change
//! (ADR 0043): the new Chat's until the first question makes the Chat, the
//! Chat's after. A panel opened again starts from the new Chat's draft, and
//! the Main window's composer finds the Chat's.

use std::path::PathBuf;

use concierge_client::Author;
use concierge_core::{AccountChoice, Harness, TaskId};
use gpui::{AppContext as _, Context, Entity, EventEmitter, Subscription};

use crate::model::attachments::Attachments;
use crate::model::draft::{Draft, DraftFor, took_edit};
use crate::model::placement::Accounts;
use crate::model::quick::{Answer, Phase};
use crate::model::timeline::{Item, Timeline};
use crate::state::app::AppState;
use crate::state::composer::look_up;
use crate::state::task::{Refused, Sent, TaskModel};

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
                cx.subscribe(&model, |this, _, _: &Sent, cx| this.sent(cx)),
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
    /// The Attachments that go with the last question.
    asked_with: Vec<PathBuf>,
    /// The Attachments for the next question.
    attachments: Attachments,
    /// Which of the Chat's questions is being answered, counting from one.
    number: usize,
    answer: Answer,
    /// Why the last question didn't go out, until the next one.
    error: Option<String>,
    /// The first question is waiting for its Chat to be made.
    creating: bool,
    /// The Harness the user picked for the Chat the first question makes;
    /// the default for new Tasks until then.
    picked: Option<Harness>,
    /// The Account the user picked for that Chat; the Default Account until
    /// then.
    picked_account: Option<AccountChoice>,
    /// What the box holds, and where its cursor is as a byte offset.
    text: String,
    cursor: usize,
    /// Whether a question was on its way when the draft was last saved.
    busy: bool,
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
            asked_with: Vec::new(),
            attachments: Attachments::default(),
            number: 0,
            answer: Answer::default(),
            error: None,
            creating: false,
            picked: None,
            picked_account: None,
            text: String::new(),
            cursor: 0,
            busy: false,
        }
    }

    /// Takes up the draft the box left when it was last open, and returns
    /// it for the view to put in the box.
    pub(crate) fn restore(&mut self, cx: &mut Context<'_, Self>) -> Draft {
        let owner = self.owner(cx);
        let draft = self
            .app
            .read(cx)
            .composer_draft(owner)
            .cloned()
            .unwrap_or_default();
        draft.text().clone_into(&mut self.text);
        self.cursor = draft.cursor();
        self.attachments.add(
            draft
                .files()
                .iter()
                .map(|path| (false, path.clone()))
                .collect(),
        );
        cx.notify();
        draft
    }

    /// Takes in the box's text and cursor after the user changed either.
    pub(crate) fn edited(&mut self, text: &str, cursor: usize, cx: &mut Context<'_, Self>) {
        if took_edit(&mut self.text, &mut self.cursor, text, cursor) {
            self.save(cx);
        }
    }

    /// Whose draft the box holds: the Chat's once it exists.
    fn owner(&self, cx: &gpui::App) -> DraftFor {
        self.chat_id(cx).map_or(DraftFor::NewChat, DraftFor::Task)
    }

    /// Keeps what the box holds as its draft. A question on its way has
    /// left it, so only what was typed and the Attachments added since stay;
    /// one that didn't go out is saved again once that is known, from the
    /// box that still holds it.
    fn save(&mut self, cx: &mut Context<'_, Self>) {
        self.busy = self.is_busy(cx);
        let draft = if self.busy {
            let (text, cursor) = if self.question.as_deref() == Some(self.text.trim()) {
                (String::new(), 0)
            } else {
                (self.text.clone(), self.cursor)
            };
            Draft::new(text, cursor, self.attachments.staying())
        } else {
            Draft::new(
                self.text.clone(),
                self.cursor,
                self.attachments.files().to_vec(),
            )
        };
        let owner = self.owner(cx);
        self.app
            .update(cx, |app, _| app.save_composer_draft(owner, draft));
    }

    /// Saves the draft when a question starts or stops being on its way.
    fn save_when_busy_changes(&mut self, cx: &mut Context<'_, Self>) {
        if self.is_busy(cx) != self.busy {
            self.save(cx);
        }
    }

    /// Asks `text` with the Attachments: in a new Chat the first time, in
    /// the same Chat after.
    pub(crate) fn submit(&mut self, text: &str, cx: &mut Context<'_, Self>) {
        let text = text.trim();
        if (text.is_empty() && self.attachments.files().is_empty()) || self.is_busy(cx) {
            return;
        }
        self.phase = Phase::Asking;
        self.question = Some(text.to_owned());
        self.asked_with = self.attachments.files().to_vec();
        self.attachments.on_its_way(self.asked_with.clone());
        self.error = None;
        if let Some(chat) = self.chat.as_ref().map(|chat| chat.model.clone()) {
            self.send(&chat, cx);
        } else {
            self.creating = true;
            let panel = cx.weak_entity();
            // A pick the Machine has since left falls back to the Default
            // Account.
            let account = self.picked_account.map(|_| self.account(cx));
            // The app waits for the Chat, not this panel: if the panel closes
            // first, the app sends the question itself.
            self.app.update(cx, |app, cx| {
                app.create_chat_detached(
                    self.picked,
                    account,
                    text.to_owned(),
                    self.asked_with.clone(),
                    move |created, cx| {
                        panel
                            .update(cx, |panel, cx| panel.created(created, cx))
                            .is_ok()
                    },
                    cx,
                );
            });
        }
        self.save_when_busy_changes(cx);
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
                // The draft moves to the Chat: the next new Chat starts empty.
                self.app.update(cx, |app, _| {
                    app.save_composer_draft(DraftFor::NewChat, Draft::default());
                });
                self.chat = Some(Chat::watch(model.clone(), cx));
                self.picked = None;
                self.picked_account = None;
                self.send(&model, cx);
                self.save(cx);
            }
            Err(message) => {
                self.phase = Phase::after_failure(false);
                self.error = Some(message);
            }
        }
        self.save_when_busy_changes(cx);
        cx.notify();
    }

    /// The question reached the Chat. The box is cleared only when it still
    /// holds the question: what was typed while it was on its way stays, as
    /// the next draft.
    fn sent(&mut self, cx: &mut Context<'_, Self>) {
        self.attachments.sent();
        let unchanged = self.question.as_deref() == Some(self.text.trim());
        if unchanged {
            self.text.clear();
            self.cursor = 0;
        }
        self.save(cx);
        if unchanged {
            cx.emit(Asked);
        }
        cx.notify();
    }

    fn send(&mut self, chat: &Entity<TaskModel>, cx: &mut Context<'_, Self>) {
        let Some(question) = self.question.clone() else {
            return;
        };
        self.number = questions(chat.read(cx).timeline()) + 1;
        let attachments = self.asked_with.clone();
        chat.update(cx, |chat, cx| {
            chat.send(question, attachments, Refused::BackToDraft, cx)
        });
        self.refresh(cx);
    }

    /// Adds files to go with the next question: each once, no directories,
    /// and no more than the daemon takes.
    #[expect(
        clippy::unused_self,
        reason = "runs through `Entity::update`, which hands it the state"
    )]
    pub(crate) fn add_attachments(&mut self, paths: Vec<PathBuf>, cx: &mut Context<'_, Self>) {
        let looked_up = look_up(paths, cx);
        cx.spawn(async move |this, cx| {
            let looked_up = looked_up.await;
            let _gone = this.update(cx, |this, cx| {
                this.attachments.add(looked_up);
                this.save(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Takes in what a paste brought: the files to add, or why there are
    /// none, such as a pasted picture that couldn't be kept.
    pub(crate) fn take_in(
        &mut self,
        pasted: Result<Vec<PathBuf>, String>,
        cx: &mut Context<'_, Self>,
    ) {
        match pasted {
            Ok(paths) => self.add_attachments(paths, cx),
            Err(problem) => {
                self.attachments.refuse(problem);
                cx.notify();
            }
        }
    }

    /// Takes Attachment `index` off the next question.
    pub(crate) fn remove_attachment(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if self.attachments.remove(index) {
            self.save(cx);
            cx.notify();
        }
    }

    pub(crate) fn attachments(&self) -> &[PathBuf] {
        self.attachments.files()
    }

    /// Why an Attachment was turned away.
    pub(crate) fn attachment_problem(&self) -> Option<&str> {
        self.attachments.problem()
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
        self.save_when_busy_changes(cx);
        cx.notify();
    }

    /// Shows `chat` answering `question` without sending anything, for the
    /// UI snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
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

    /// Whether the Main window shows the Setup screen: Claude Code isn't
    /// installed or signed in, and the panel points there.
    pub(crate) fn needs_setup(&self, cx: &gpui::App) -> bool {
        self.app.read(cx).setup().is_some()
    }

    /// The Harnesses the panel offers for its Chat: none once the Chat
    /// exists or is being made, since its conversation has started, and none
    /// unless more than one is installed.
    pub(crate) fn offered_harnesses(&self, cx: &gpui::App) -> Vec<Harness> {
        if self.chat.is_some() || self.creating {
            return Vec::new();
        }
        self.app.read(cx).new_task_harness().offered().to_vec()
    }

    /// The Harness the Chat starts on, or runs on once it exists: the pick,
    /// else the default for new Tasks. `None` until the daemon has said
    /// which are installed.
    pub(crate) fn harness(&self, cx: &gpui::App) -> Option<Harness> {
        if let Some(chat) = &self.chat {
            return Some(chat.model.read(cx).harness());
        }
        let new_task = self.app.read(cx).new_task_harness();
        self.picked
            .filter(|picked| new_task.offered().contains(picked))
            .or_else(|| new_task.chosen())
    }

    /// Picks the Harness the first question's Chat starts on.
    pub(crate) fn pick_harness(&mut self, harness: Harness, cx: &mut Context<'_, Self>) {
        if self.chat.is_none() && !self.creating {
            self.picked = Some(harness);
            cx.notify();
        }
    }

    /// The places the panel offers its Chat: none once the Chat exists or
    /// is being made, and none while the Machine has fewer than two
    /// Accounts, when the Chat goes to the Default Account (ADR 0099).
    pub(crate) fn offered_accounts(&self, cx: &gpui::App) -> Vec<AccountChoice> {
        let accounts = self.app.read(cx).accounts();
        if self.chat.is_some() || self.creating || !accounts.offers_chat_choice() {
            return Vec::new();
        }
        accounts.choices()
    }

    /// Where the Chat starts: the pick, while the panel still offers it,
    /// else the Default Account.
    pub(crate) fn account(&self, cx: &gpui::App) -> AccountChoice {
        let accounts = self.app.read(cx).accounts();
        self.picked_account
            .filter(|picked| accounts.offers_chat_choice() && accounts.choices().contains(picked))
            .unwrap_or_else(|| accounts.default_choice())
    }

    /// The Machine's Accounts, as the app last heard.
    pub(crate) fn accounts(&self, cx: &gpui::App) -> Accounts {
        self.app.read(cx).accounts().clone()
    }

    /// Picks the Account the first question's Chat starts in.
    pub(crate) fn pick_account(&mut self, account: AccountChoice, cx: &mut Context<'_, Self>) {
        if self.chat.is_none() && !self.creating {
            self.picked_account = Some(account);
            cx.notify();
        }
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
    use std::path::PathBuf;

    use concierge_core::{AccountChoice, Harness, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use serde_json::json;
    use tempfile::TempDir;
    use tokio::runtime::Runtime;

    use super::QuickPanelState;
    use crate::model::draft::DraftFor;
    use crate::model::grants::HELD_BACK;
    use crate::model::quick::Phase;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};
    use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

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
    fn a_closed_panels_draft_comes_back_in_the_next_panel(cx: &mut TestAppContext) {
        let (app, panel, _runtime) = panel(cx);
        panel.update(cx, |panel, cx| {
            panel.edited("Plan my week", 4, cx);
            panel.add_attachments(vec![PathBuf::from("/tmp/calendar.ics")], cx);
        });
        cx.run_until_parked();
        drop(panel);

        let next = cx.new(|_| QuickPanelState::new(app.clone()));
        let draft = next.update(cx, QuickPanelState::restore);

        assert_eq!(draft.text(), "Plan my week");
        assert_eq!(draft.cursor(), 4);
        next.read_with(cx, |next, _| {
            assert_eq!(next.attachments(), [PathBuf::from("/tmp/calendar.ics")]);
        });
    }

    #[gpui::test]
    fn a_first_question_leaves_the_new_chats_draft_and_comes_back_when_it_cant_go_out(
        cx: &mut TestAppContext,
    ) {
        let (app, panel, _runtime) = panel(cx);
        let new_chat = |cx: &mut TestAppContext| {
            app.read_with(cx, |app, _| {
                app.composer_draft(DraftFor::NewChat)
                    .map(|draft| draft.text().to_owned())
            })
        };
        panel.update(cx, |panel, cx| panel.edited("Plan my week", 12, cx));
        assert_eq!(new_chat(cx).as_deref(), Some("Plan my week"));

        panel.update(cx, |panel, cx| panel.submit("Plan my week", cx));
        assert_eq!(new_chat(cx), None);
        cx.run_until_parked();

        // No daemon made the Chat, so the question is still the draft.
        assert_eq!(new_chat(cx).as_deref(), Some("Plan my week"));
    }

    #[gpui::test]
    fn once_the_chat_exists_the_box_holds_the_chats_draft(cx: &mut TestAppContext) {
        let (app, panel, _runtime) = panel(cx);
        panel.update(cx, |panel, cx| {
            panel.question = Some("Plan my week".to_owned());
            panel.created(Ok(chat_id()), cx);
            panel.edited("And the weekend?", 16, cx);
        });

        app.read_with(cx, |app, _| {
            let draft = app.composer_draft(DraftFor::Task(chat_id())).unwrap();
            assert_eq!(draft.text(), "And the weekend?");
            assert_eq!(app.composer_draft(DraftFor::NewChat), None);
        });
    }

    #[gpui::test]
    fn what_was_typed_while_the_question_was_on_its_way_stays_in_the_box(cx: &mut TestAppContext) {
        let (_app, panel, _runtime) = panel(cx);
        panel.update(cx, |panel, cx| {
            panel.question = Some("Plan my week".to_owned());
            panel.edited("Plan my week\nAnd the weekend?", 29, cx);
            panel.sent(cx);
        });
        panel.read_with(cx, |panel, _| {
            assert_eq!(panel.text, "Plan my week\nAnd the weekend?");
        });

        panel.update(cx, |panel, cx| {
            panel.edited("Plan my week ", 13, cx);
            panel.sent(cx);
        });
        panel.read_with(cx, |panel, _| assert_eq!(panel.text, ""));
    }

    #[gpui::test]
    fn what_was_typed_while_the_chat_was_made_is_kept_and_moves_to_the_chat(
        cx: &mut TestAppContext,
    ) {
        let (app, panel, _runtime) = panel(cx);
        let draft = |owner, cx: &mut TestAppContext| {
            app.read_with(cx, |app, _| {
                app.composer_draft(owner).map(|d| d.text().to_owned())
            })
        };
        panel.update(cx, |panel, cx| {
            panel.question = Some("Plan my week".to_owned());
            panel.creating = true;
            panel.edited("And the weekend?", 16, cx);
        });
        assert_eq!(
            draft(DraftFor::NewChat, cx).as_deref(),
            Some("And the weekend?")
        );

        panel.update(cx, |panel, cx| panel.created(Ok(chat_id()), cx));

        assert_eq!(draft(DraftFor::NewChat, cx), None);
        assert_eq!(
            draft(DraftFor::Task(chat_id()), cx).as_deref(),
            Some("And the weekend?")
        );
    }

    /// A panel whose app reached `fake`, with both Harnesses installed and
    /// Claude Code the default.
    fn connected_panel(
        fake: &FakeDaemon,
        cx: &mut TestAppContext,
    ) -> (Entity<QuickPanelState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
            app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
        });
        let panel = cx.new(|_| QuickPanelState::new(app));
        (panel, runtime)
    }

    #[gpui::test]
    fn the_first_question_makes_its_chat_on_the_harness_picked_for_it(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
        let (panel, _runtime) = connected_panel(&fake, cx);
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.offered_harnesses(cx), Harness::ALL);
            assert_eq!(panel.harness(cx), Some(Harness::ClaudeCode));
        });

        panel.update(cx, |panel, cx| panel.pick_harness(Harness::Codex, cx));
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.harness(cx), Some(Harness::Codex));
        });
        panel.update(cx, |panel, cx| panel.submit("Plan my week", cx));
        wait_until(cx, |cx| panel.read_with(cx, |panel, cx| !panel.is_busy(cx)));

        let started = fake.requests("create_task");
        assert_eq!(started.len(), 1);
        assert_eq!(started[0]["harness"], json!("codex"));
        // The daemon refused the Chat, so the pick stays for the next try.
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.harness(cx), Some(Harness::Codex));
        });
    }

    const WORK: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a2";
    const HOME: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";

    /// Signs the panel's app in to the Accounts `ids`, earliest first.
    fn sign_in(panel: &Entity<QuickPanelState>, ids: &[&str], cx: &mut TestAppContext) {
        let app = panel.read_with(cx, |panel, _| panel.app.clone());
        let entries: Vec<_> = ids
            .iter()
            .map(|id| concierge_client::AccountEntry {
                account: id.parse().unwrap(),
                server: format!("https://{id}.example"),
                email: "ada@example.com".to_owned(),
                alias: None,
                machines: Vec::new(),
                problem: None,
                sync: None,
                signed_out_elsewhere: false,
            })
            .collect();
        app.update(cx, |app, cx| app.take_in_accounts(&entries, cx));
    }

    #[gpui::test]
    fn no_account_is_offered_until_the_machine_has_two(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
        let (panel, _runtime) = connected_panel(&fake, cx);
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.offered_accounts(cx), []);
            assert_eq!(panel.account(cx), AccountChoice::ThisMachineOnly);
        });

        sign_in(&panel, &[WORK], cx);

        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.offered_accounts(cx), []);
            // The first Account until the daemon names a Default Account.
            assert_eq!(
                panel.account(cx),
                AccountChoice::Account(WORK.parse().unwrap())
            );
        });

        sign_in(&panel, &[WORK, HOME], cx);

        panel.read_with(cx, |panel, cx| {
            assert_eq!(
                panel.offered_accounts(cx),
                [
                    AccountChoice::Account(WORK.parse().unwrap()),
                    AccountChoice::Account(HOME.parse().unwrap()),
                    AccountChoice::ThisMachineOnly
                ]
            );
        });

        // A pick made with two Accounts doesn't outlive the chip.
        panel.update(cx, |panel, cx| {
            panel.pick_account(AccountChoice::ThisMachineOnly, cx);
        });
        sign_in(&panel, &[WORK], cx);
        panel.read_with(cx, |panel, cx| {
            assert_eq!(
                panel.account(cx),
                AccountChoice::Account(WORK.parse().unwrap())
            );
        });
    }

    #[gpui::test]
    fn the_first_question_makes_its_chat_in_the_account_picked_for_it(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
        let (panel, _runtime) = connected_panel(&fake, cx);
        sign_in(&panel, &[WORK, HOME], cx);

        panel.update(cx, |panel, cx| {
            panel.pick_account(AccountChoice::ThisMachineOnly, cx);
            panel.submit("Plan my week", cx);
        });
        wait_until(cx, |cx| panel.read_with(cx, |panel, cx| !panel.is_busy(cx)));

        assert_eq!(
            fake.requests("create_task")[0]["account"],
            json!("this-machine")
        );
    }

    #[gpui::test]
    fn without_a_pick_the_chat_starts_on_the_default_harness(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
        let (panel, _runtime) = connected_panel(&fake, cx);

        panel.update(cx, |panel, cx| panel.submit("Plan my week", cx));
        wait_until(cx, |cx| panel.read_with(cx, |panel, cx| !panel.is_busy(cx)));

        assert_eq!(
            fake.requests("create_task")[0]["harness"],
            json!("claude-code")
        );
    }

    #[gpui::test]
    fn no_harness_is_offered_once_the_chat_exists(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|_| refused("unsupported", "not in this test"));
        let (panel, _runtime) = connected_panel(&fake, cx);

        panel.update(cx, |panel, cx| {
            panel.question = Some("Plan my week".to_owned());
            panel.created(Ok(chat_id()), cx);
        });

        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.offered_harnesses(cx), []);
        });
    }

    #[gpui::test]
    fn nothing_pops_out_before_there_is_a_chat(cx: &mut TestAppContext) {
        let (app, panel, _runtime) = panel(cx);

        let popped = panel.update(cx, |panel, cx| panel.pop_out(cx));

        assert_eq!(popped, None);
        app.read_with(cx, |app, _| assert_eq!(app.selected(), None));
    }

    /// A file of its own to attach, in a directory kept for the test.
    fn a_file(name: &str) -> (TempDir, PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(name);
        std::fs::write(&path, name).unwrap();
        (directory, path)
    }

    #[gpui::test]
    fn attachments_alone_ask_and_stay_when_the_question_cant_go_out(cx: &mut TestAppContext) {
        let (_app, panel, _runtime) = panel(cx);
        let (_directory, report) = a_file("report.pdf");
        panel.update(cx, |panel, cx| {
            panel.add_attachments(vec![report.clone()], cx);
        });
        cx.run_until_parked();

        panel.update(cx, |panel, cx| panel.submit("", cx));
        cx.run_until_parked();

        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.question(), Some(""));
            assert_eq!(panel.error(cx), Some(NOT_CONNECTED));
            assert_eq!(panel.attachments(), std::slice::from_ref(&report));
        });
    }

    #[gpui::test]
    fn a_question_takes_its_attachments_and_they_clear_once_it_is_in_the_chat(
        cx: &mut TestAppContext,
    ) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("send_message") => done(),
            _ => refused("unsupported", "not in this test"),
        });
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
        let panel = cx.new(|_| QuickPanelState::new(app.clone()));
        let (_directory, report) = a_file("report.pdf");
        panel.update(cx, |panel, cx| {
            // The Chat a first question made, nothing asked in it yet.
            panel.created(Ok(chat_id()), cx);
            panel.add_attachments(vec![report.clone()], cx);
        });
        cx.run_until_parked();

        panel.update(cx, |panel, cx| panel.submit("Summarise this", cx));
        wait_until(cx, |cx| {
            panel.read_with(cx, |panel, _| panel.attachments().is_empty())
        });

        assert_eq!(
            fake.requests("send_message"),
            [json!({
                "type": "send_message",
                "task": chat_id().to_string(),
                "text": "Summarise this",
                "attachments": [report],
            "without_unmapped": false,
            })]
        );
    }
}
