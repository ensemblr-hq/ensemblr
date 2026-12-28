//! [`ComposerState`]: what the Task view's composer holds beside its text:
//! the Attachments waiting to go with the next message, and the "/" and "@"
//! popup with the file search behind it.
//!
//! The text field itself is a GPUI view, so the composer's view tells this
//! state what the text and cursor are after every change, and applies the
//! [`Edit`] a pick returns.
//!
//! What the composer holds is its Task's draft: the state saves it in the
//! app after every change and starts from it, so switching Task and coming
//! back finds the text, the cursor and the Attachments again (ADR 0043).

use std::path::PathBuf;
use std::time::Duration;

use concierge_client::{CommandOption, FileMatch};
use concierge_core::ThinkingLevel;
use gpui::{App, AppContext as _, Context, Entity, Subscription, Task};

use crate::model::attachments::{Attachments, NO_FOLDERS};
use crate::model::composer::{
    Edit, Trigger, TriggerKind, can_send, complete, matching_commands, trigger_at,
};
use crate::model::draft::{Draft, DraftFor, took_edit};
use crate::state::app::NOT_CONNECTED;
use crate::state::folder_chooser::choose_files;
use crate::state::task::{Refused, Sent, TaskModel};
use crate::words::tr_with;

/// How long typing after "@" pauses before the daemon is asked for files.
pub(crate) const SEARCH_DELAY: Duration = Duration::from_millis(120);

/// How many files the "@" popup lists.
const FILE_LIMIT: u32 = 20;

/// The draft `task`'s composer left, or an empty one.
fn draft_of(task: &Entity<TaskModel>, cx: &App) -> Draft {
    let model = task.read(cx);
    model
        .app()
        .read(cx)
        .composer_draft(DraftFor::Task(model.id()))
        .cloned()
        .unwrap_or_default()
}

/// The Attachments `draft` holds. Its files were checked when they were
/// added, so none is a directory.
fn attachments_of(draft: &Draft) -> Attachments {
    let mut attachments = Attachments::default();
    attachments.add(
        draft
            .files()
            .iter()
            .map(|path| (false, path.clone()))
            .collect(),
        NO_FOLDERS,
    );
    attachments
}

/// Pairs each of `paths` with whether it is a directory, looked up off the
/// UI thread, since a path on a stalled network mount can take its time to
/// answer.
pub(crate) fn look_up(paths: Vec<PathBuf>, cx: &App) -> Task<Vec<(bool, PathBuf)>> {
    cx.background_spawn(async move {
        paths
            .into_iter()
            .map(|path| (path.is_dir(), path))
            .collect()
    })
}

/// What the popup offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Suggestions {
    /// The slash commands matching what was typed after "/", best first.
    Commands(Vec<CommandOption>),
    /// The files matching what was typed after "@", best first.
    Files {
        files: Vec<FileMatch>,
        /// Whether the daemon is still looking for what was last typed.
        searching: bool,
        /// Why the last search failed.
        failed: Option<String>,
    },
}

impl Suggestions {
    /// How many items can be picked.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Commands(commands) => commands.len(),
            Self::Files { files, .. } => files.len(),
        }
    }
}

/// The open popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Popup {
    trigger: Trigger,
    suggestions: Suggestions,
    selected: usize,
}

impl Popup {
    pub(crate) const fn suggestions(&self) -> &Suggestions {
        &self.suggestions
    }

    /// The item Enter or Tab picks.
    pub(crate) const fn selected(&self) -> usize {
        self.selected
    }

    /// Whether it lists anything to pick.
    pub(crate) fn has_items(&self) -> bool {
        self.suggestions.len() > 0
    }

    /// Whether the daemon is still looking for the files of what was typed:
    /// any listed are still those of what was typed before.
    pub(crate) const fn is_searching(&self) -> bool {
        matches!(
            self.suggestions,
            Suggestions::Files {
                searching: true,
                ..
            }
        )
    }
}

/// The composer of one Task.
pub(crate) struct ComposerState {
    task: Entity<TaskModel>,
    attachments: Attachments,
    text: String,
    cursor: usize,
    popup: Option<Popup>,
    /// The trigger the user closed the popup on, which stays closed until
    /// the cursor leaves it.
    dismissed: Option<(TriggerKind, usize)>,
    /// What the latest file search asked for.
    searched: Option<String>,
    /// Counts searches, so an answer to an older one is dropped.
    generation: u64,
    searching: Option<Task<()>>,
    /// The file each Mention picked from the "@" popup names, by the text
    /// after its "@".
    picked: Vec<(String, PathBuf)>,
    /// What the warning strip says about files from another Account.
    reach: Option<String>,
    /// What the daemon was last asked about them.
    reach_asked: reach::Asked,
    reach_check: Option<Task<()>>,
    /// How many file drops, pastes or choices are still being looked at.
    looking_up: usize,
    _subscriptions: Vec<Subscription>,
}

impl ComposerState {
    /// The composer of `task`, holding the draft it left when last open.
    pub(crate) fn new(task: Entity<TaskModel>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![
            // New slash commands, say once `claude` started; another Account
            // for the Task changes what its message reaches.
            cx.observe(&task, |this, _, cx| {
                this.update_popup(cx);
                this.check_reach(cx);
            }),
            cx.subscribe(&task, |this, _, _: &Sent, cx| this.sent(cx)),
        ];
        let draft = draft_of(&task, cx);
        Self {
            task,
            attachments: attachments_of(&draft),
            text: draft.text().to_owned(),
            cursor: draft.cursor(),
            popup: None,
            dismissed: None,
            searched: None,
            generation: 0,
            searching: None,
            picked: Vec::new(),
            reach: None,
            reach_asked: reach::Asked::default(),
            reach_check: None,
            looking_up: 0,
            _subscriptions: subscriptions,
        }
    }

    /// Takes up its Task's draft again after something outside the composer
    /// changed it, as when a message the daemon refused went back into it,
    /// and returns the text and cursor for the view to put in the field.
    pub(crate) fn reload(&mut self, cx: &mut Context<'_, Self>) -> Edit {
        let draft = draft_of(&self.task, cx);
        self.attachments = attachments_of(&draft);
        draft.text().clone_into(&mut self.text);
        self.cursor = draft.cursor();
        self.update_popup(cx);
        self.check_reach(cx);
        Edit {
            text: self.text.clone(),
            cursor: self.cursor,
        }
    }

    /// The Task this composer writes to, for the tests and the scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn task(&self) -> &Entity<TaskModel> {
        &self.task
    }

    /// Takes in the text and the cursor after the user changed either.
    pub(crate) fn edited(&mut self, text: &str, cursor: usize, cx: &mut Context<'_, Self>) {
        let typed = self.text != text;
        if took_edit(&mut self.text, &mut self.cursor, text, cursor) {
            if typed {
                let empty = self.text.trim().is_empty();
                self.task.update(cx, |task, cx| task.composing(empty, cx));
            }
            self.update_popup(cx);
            self.save(cx);
            self.check_reach(cx);
        }
    }

    /// Keeps what the composer holds as its Task's draft. A sent message
    /// left it as it went, for the history; one the daemon refuses stays
    /// there while the Task is open, and goes back into the draft when it
    /// closes (ADR 0052).
    fn save(&self, cx: &mut Context<'_, Self>) {
        let task = self.task.read(cx);
        let draft = Draft::new(
            self.text.clone(),
            self.cursor,
            self.attachments.files().to_vec(),
        );
        let (owner, app) = (DraftFor::Task(task.id()), task.app().clone());
        app.update(cx, |app, _| app.save_composer_draft(owner, draft));
    }
}

/// The popup of slash commands and files, the search behind it, and what the
/// user does to the draft from there.
impl ComposerState {
    /// Opens, refreshes or closes the popup for the text and cursor.
    fn update_popup(&mut self, cx: &mut Context<'_, Self>) {
        let trigger = trigger_at(&self.text, self.cursor);
        let key = trigger
            .as_ref()
            .map(|trigger| (trigger.kind, trigger.start));
        if key != self.dismissed {
            self.dismissed = None;
        }
        let trigger = trigger.filter(|_| self.dismissed.is_none());
        let previous = self.popup.take();
        self.popup = match trigger {
            Some(trigger) if trigger.kind == TriggerKind::Mention => {
                Some(self.file_popup(trigger, previous, cx))
            }
            Some(trigger) => {
                self.stop_search();
                self.command_popup(trigger, previous, cx)
            }
            None => {
                self.stop_search();
                None
            }
        };
        cx.notify();
    }

    /// The slash commands matching `trigger`; none when nothing matches.
    fn command_popup(
        &self,
        trigger: Trigger,
        previous: Option<Popup>,
        cx: &Context<'_, Self>,
    ) -> Option<Popup> {
        let commands: Vec<CommandOption> =
            matching_commands(&self.task.read(cx).options().commands, &trigger.query)
                .into_iter()
                .cloned()
                .collect();
        if commands.is_empty() {
            return None;
        }
        let selected = previous
            .filter(|previous| previous.trigger == trigger)
            .map_or(0, |previous| previous.selected.min(commands.len() - 1));
        Some(Popup {
            trigger,
            suggestions: Suggestions::Commands(commands),
            selected,
        })
    }

    /// The files for `trigger`: the last search's while it still matches,
    /// or a new search, keeping the old files on show until it answers.
    fn file_popup(
        &mut self,
        trigger: Trigger,
        previous: Option<Popup>,
        cx: &mut Context<'_, Self>,
    ) -> Popup {
        let previous = previous.filter(|previous| {
            previous.trigger.kind == TriggerKind::Mention && previous.trigger.start == trigger.start
        });
        if let Some(previous) = previous
            .as_ref()
            .filter(|_| self.searched.as_deref() == Some(trigger.query.as_str()))
        {
            return Popup {
                trigger,
                ..previous.clone()
            };
        }
        self.search(trigger.query.clone(), cx);
        let files = match previous.map(|previous| previous.suggestions) {
            Some(Suggestions::Files { files, .. }) => files,
            _ => Vec::new(),
        };
        Popup {
            trigger,
            suggestions: Suggestions::Files {
                files,
                searching: true,
                failed: None,
            },
            selected: 0,
        }
    }

    /// Asks the daemon for files matching `query` once typing pauses for
    /// [`SEARCH_DELAY`]. A newer search drops this one, or its answer.
    fn search(&mut self, query: String, cx: &mut Context<'_, Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.searched = Some(query.clone());
        self.searching = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let Ok(request) = this.update(cx, |this, cx| {
                let task = this.task.read(cx);
                let id = task.id();
                let app = task.app().read(cx);
                app.client().cloned().map(|client| {
                    app.io()
                        .run(async move { client.find_files(id, query, FILE_LIMIT).await })
                })
            }) else {
                return;
            };
            let found = match request {
                Some(request) => match request.await {
                    Some(Ok(files)) => Ok(files),
                    Some(Err(error)) => Err(tr_with(
                        "app-couldnt-look-for-files",
                        &[("error", error.to_string().into())],
                    )),
                    // The runtime is shutting down with the app.
                    None => return,
                },
                None => Err(NOT_CONNECTED.to_string()),
            };
            let _gone = this.update(cx, |this, cx| this.found(generation, found, cx));
        }));
    }

    /// Shows the files search `generation` found, unless a newer one went
    /// out since.
    fn found(
        &mut self,
        generation: u64,
        found: Result<Vec<FileMatch>, String>,
        cx: &mut Context<'_, Self>,
    ) {
        if generation != self.generation {
            return;
        }
        self.searching = None;
        if let Some(popup) = &mut self.popup {
            let (files, failed) = match found {
                Ok(files) => (files, None),
                Err(failed) => (Vec::new(), Some(failed)),
            };
            popup.selected = 0;
            popup.suggestions = Suggestions::Files {
                files,
                searching: false,
                failed,
            };
        }
        cx.notify();
    }

    fn stop_search(&mut self) {
        self.generation += 1;
        self.searching = None;
        self.searched = None;
    }

    /// Moves the popup's selection by `delta`, wrapping around its ends.
    pub(crate) fn move_selection(&mut self, delta: isize, cx: &mut Context<'_, Self>) {
        let Some(popup) = &mut self.popup else {
            return;
        };
        let Ok(len) = isize::try_from(popup.suggestions.len()) else {
            return;
        };
        if len == 0 {
            return;
        }
        let selected = isize::try_from(popup.selected).unwrap_or(0);
        popup.selected = usize::try_from((selected + delta).rem_euclid(len)).unwrap_or(0);
        cx.notify();
    }

    /// Picks the selected item; see [`ComposerState::pick`]. Nothing while
    /// a search runs: the files listed are still those of what was typed
    /// before.
    pub(crate) fn pick_selected(&mut self, cx: &mut Context<'_, Self>) -> Option<Edit> {
        let popup = self.popup.as_ref()?;
        if popup.is_searching() {
            return None;
        }
        let selected = popup.selected;
        self.pick(selected, cx)
    }

    /// Picks item `index` of the popup and closes it. Returns the text with
    /// the trigger's word replaced by the command or the mention, for the
    /// view to put in the text field.
    pub(crate) fn pick(&mut self, index: usize, cx: &mut Context<'_, Self>) -> Option<Edit> {
        let popup = self.popup.as_ref()?;
        let (insert, picked) = match &popup.suggestions {
            Suggestions::Commands(commands) => (format!("/{}", commands.get(index)?.name), None),
            Suggestions::Files { files, .. } => {
                let file = files.get(index)?;
                (
                    format!("@{}", file.mention),
                    Some((file.mention.clone(), file.path.clone())),
                )
            }
        };
        let edit = complete(&self.text, &popup.trigger, &insert);
        if let Some((mention, path)) = picked {
            self.picked_file(mention, path);
        }
        self.popup = None;
        self.stop_search();
        self.text.clone_from(&edit.text);
        self.cursor = edit.cursor;
        // The field's echo of this edit finds nothing new, so it saves here.
        self.save(cx);
        self.check_reach(cx);
        cx.notify();
        Some(edit)
    }

    /// Closes the popup until the cursor leaves its trigger. Returns
    /// whether one was open.
    pub(crate) fn dismiss(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let Some(popup) = self.popup.take() else {
            return false;
        };
        self.dismissed = Some((popup.trigger.kind, popup.trigger.start));
        self.stop_search();
        cx.notify();
        true
    }

    /// Adds files to go with the next message: each once, no directories,
    /// and no more than the daemon takes. Nothing sends until they are in.
    pub(crate) fn add_attachments(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        let looked_up = look_up(paths.into_iter().collect(), cx);
        self.looking_up += 1;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let looked_up = looked_up.await;
            let _gone = this.update(cx, |this, cx| {
                this.looking_up -= 1;
                this.attachments.add(looked_up, NO_FOLDERS);
                this.save(cx);
                this.check_reach(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Takes in what a paste or the file chooser brought: the files to add,
    /// or why there are none, such as a pasted picture that couldn't be
    /// kept.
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

    /// Takes in a paste that is still reading the clipboard or keeping a
    /// picture: nothing sends until it brought its files or turned out to
    /// have none (ADR 0035).
    pub(crate) fn take_in_paste(
        &mut self,
        pasting: Task<Option<Result<Vec<PathBuf>, String>>>,
        cx: &mut Context<'_, Self>,
    ) {
        self.looking_up += 1;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let pasted = pasting.await;
            let _gone = this.update(cx, |this, cx| {
                if let Some(pasted) = pasted {
                    this.take_in(pasted, cx);
                }
                this.looking_up -= 1;
                cx.notify();
            });
        })
        .detach();
    }

    /// Takes Attachment `index` off the next message.
    pub(crate) fn remove_attachment(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if self.attachments.remove(index) {
            self.save(cx);
            self.check_reach(cx);
            cx.notify();
        }
    }

    /// Asks for files through the desktop's file chooser and adds them.
    #[expect(
        clippy::unused_self,
        reason = "runs through `Entity::update`, which hands it the state"
    )]
    pub(crate) fn choose_attachments(&mut self, cx: &mut Context<'_, Self>) {
        let chosen = choose_files(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| this.take_in(chosen, cx));
        })
        .detach();
    }

    /// Sends `text` with the Attachments. The message shows in the Task's
    /// history at once and leaves the composer; one the daemon refuses
    /// stays there to send again or take back (ADR 0052).
    pub(crate) fn send(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if self.looking_up > 0 || self.update_restart_pending(cx) {
            return;
        }
        let attachments = self.attachments.files().to_vec();
        let sending = attachments.clone();
        if self.task.update(cx, |task, cx| {
            task.send(text, attachments, Refused::StaysInHistory, cx)
        }) {
            self.attachments.on_its_way(sending);
        }
    }

    /// Sends `text` with the Attachments although the Task has Folders this
    /// Machine hasn't mapped, which Claude then doesn't reach (ADR 0076).
    /// With nothing in the box, the message the daemon refused for them goes
    /// again instead.
    pub(crate) fn send_without_unmapped(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if self.looking_up > 0 || self.update_restart_pending(cx) {
            return;
        }
        let attachments = self.attachments.files().to_vec();
        if text.trim().is_empty() && attachments.is_empty() {
            self.task
                .update(cx, TaskModel::resend_refused_without_unmapped);
            return;
        }
        let sending = attachments.clone();
        if self.task.update(cx, |task, cx| {
            task.send_with(text, attachments, Refused::StaysInHistory, true, cx)
        }) {
            self.attachments.on_its_way(sending);
        }
    }

    /// The message went to the history: its text and Attachments leave the
    /// composer and its draft, and Attachments added since stay for the
    /// next message. The view clears the field.
    fn sent(&mut self, cx: &mut Context<'_, Self>) {
        self.attachments.sent();
        self.text.clear();
        self.cursor = 0;
        self.popup = None;
        self.dismissed = None;
        self.stop_search();
        self.picked.clear();
        self.save(cx);
        self.check_reach(cx);
        cx.notify();
    }

    /// Picks the model the Task runs on: `None` for Claude Code's default.
    pub(crate) fn set_model(&mut self, model: Option<String>, cx: &mut Context<'_, Self>) {
        self.task.update(cx, |task, cx| task.set_model(model, cx));
    }

    /// Picks the Account the Task's first message takes it to.
    pub(crate) fn set_account(
        &mut self,
        account: concierge_core::AccountChoice,
        cx: &mut Context<'_, Self>,
    ) {
        self.task
            .update(cx, |task, cx| task.set_account(account, cx));
    }

    /// Picks the model and the thinking level the Task runs at together:
    /// `None` for Claude Code's default in either.
    pub(crate) fn set_model_and_level(
        &mut self,
        model: Option<String>,
        level: Option<ThinkingLevel>,
        cx: &mut Context<'_, Self>,
    ) {
        self.task
            .update(cx, |task, cx| task.set_model_and_level(model, level, cx));
    }

    /// Whether Send would send something now: not while another Task is
    /// using the computer, nor while the Task's setup is changing or files
    /// dropped are still being looked at.
    pub(crate) fn can_send(&self, cx: &App) -> bool {
        let task = self.task.read(cx);
        self.looking_up == 0
            && !self.update_restart_pending(cx)
            && can_send(
                &self.text,
                self.attachments.files().len(),
                task.is_sending(),
            )
            && !task.is_changing_setup()
            && task.can_write()
            && !task.outside_session(cx)
    }

    /// Whether Send is paused while this app waits on its local restart request.
    pub(crate) fn update_restart_pending(&self, cx: &App) -> bool {
        self.task.read(cx).app().read(cx).update_restart_pending(cx)
    }

    pub(crate) fn attachments(&self) -> &[PathBuf] {
        self.attachments.files()
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        self.attachments.problem()
    }

    pub(crate) const fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// Shows `files` in the open "@" popup as if the daemon found them, for
    /// the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_files(&mut self, files: Vec<FileMatch>, cx: &mut Context<'_, Self>) {
        self.found(self.generation, Ok(files), cx);
    }

    /// What is typed in the message box.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// Where the cursor is in it, as a byte offset.
    pub(crate) const fn cursor(&self) -> usize {
        self.cursor
    }
}

mod reach;

#[cfg(test)]
mod tests;
