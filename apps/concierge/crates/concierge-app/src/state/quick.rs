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
use gpui::{AppContext as _, Context, Entity, EventEmitter, Subscription, Task};

use crate::model::attachments::{Attachments, NO_FOLDERS_QUICK};
use crate::model::draft::{Draft, DraftFor, took_edit};
use crate::model::failure::CONTINUE;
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
    /// How many pastes or drops are still being looked at: nothing is asked
    /// until they brought their files (ADR 0035).
    looking_up: usize,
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
            looking_up: 0,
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
            NO_FOLDERS_QUICK,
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
        if (text.is_empty() && self.attachments.files().is_empty())
            || self.is_busy(cx)
            || self.looking_up > 0
            || self.update_restart_pending(cx)
        {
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

    /// Has the Chat pick up the turn that stopped. What the box holds stays.
    pub(crate) fn continue_chat(&mut self, cx: &mut Context<'_, Self>) {
        let Some(chat) = self.chat.as_ref().map(|chat| chat.model.clone()) else {
            return;
        };
        let number = questions(chat.read(cx).timeline()) + 1;
        if chat.update(cx, |chat, cx| chat.send_unboxed(CONTINUE.to_owned(), cx)) {
            self.phase = Phase::Asking;
            self.question = Some(CONTINUE.to_owned());
            self.asked_with = Vec::new();
            self.error = None;
            self.number = number;
            self.refresh(cx);
        }
    }

    /// Whether asking from the Quick panel is paused for this app's restart.
    pub(crate) fn update_restart_pending(&self, cx: &gpui::App) -> bool {
        self.app.read(cx).update_restart_pending(cx)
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
    pub(crate) fn add_attachments(&mut self, paths: Vec<PathBuf>, cx: &mut Context<'_, Self>) {
        let looked_up = look_up(paths, cx);
        self.looking_up += 1;
        cx.spawn(async move |this, cx| {
            let looked_up = looked_up.await;
            let _gone = this.update(cx, |this, cx| {
                this.looking_up -= 1;
                this.attachments.add(looked_up, NO_FOLDERS_QUICK);
                this.save(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Takes in a paste that is still reading the clipboard or keeping a
    /// picture: the files it brings, or why there are none, such as a
    /// picture that couldn't be kept. Nothing is asked until it lands.
    pub(crate) fn take_in_paste(
        &mut self,
        pasting: Task<Option<Result<Vec<PathBuf>, String>>>,
        cx: &mut Context<'_, Self>,
    ) {
        self.looking_up += 1;
        cx.spawn(async move |this, cx| {
            let pasted = pasting.await;
            let _gone = this.update(cx, |this, cx| {
                this.looking_up -= 1;
                match pasted {
                    Some(Ok(paths)) => this.add_attachments(paths, cx),
                    Some(Err(problem)) => this.attachments.refuse(problem),
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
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
mod tests;
