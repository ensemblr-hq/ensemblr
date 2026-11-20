//! [`TaskModel`]: the Task open in the Main window, following the daemon's
//! subscription to it.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use concierge_client::{
    ClaudeOptions, Client, ClientError, ContextWindowUsage, Entry, EntryKind, FailureKind,
    PermissionAnswer, Sharing, TaskEvent, TaskInfo, TaskState, Update, WaitingChange,
};
use concierge_core::{AccessLevel, Grant, TaskId};
use gpui::{App, Context, Entity, EventEmitter, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::latency;
use crate::model::grants::HELD_BACK;
use crate::model::question::QuestionForm;
use crate::model::sharing::TypingThrottle;
use crate::model::timeline::{Timeline, is_on_a_turn};
use crate::state::app::{AppState, NOT_CONNECTED};
use refresh::{ProjectPlaces, Refresh};
pub(crate) use sharing::Invited;

/// The first pause before asking the daemon again after a transient
/// failure. It doubles up to [`RETRY_MAX`].
const RETRY_START: Duration = Duration::from_millis(200);
const RETRY_MAX: Duration = Duration::from_secs(2);

/// What following a Task reports.
#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "feeds are read one at a time, so boxing the update would only add an allocation \
              to every change"
)]
pub(crate) enum TaskFeed {
    /// The Task's history so far and the state its updates start from.
    /// Comes first, and again after a reconnect.
    Attached {
        /// The history, oldest first.
        history: Vec<Entry>,
        /// The state the updates start from.
        state: Box<TaskState>,
    },
    /// Something changed in the Task.
    Update(Update),
    /// The connection dropped; the subscription reconnects by itself.
    Disconnected,
    /// The Task can't be followed any more.
    Failed(String),
    /// The daemon has no such Task: it was deleted, or never existed.
    Deleted,
}

/// The user's message left the box it was typed in, which can be cleared:
/// it reached the Task's history, or shows pending at its end until it
/// does (see [`Refused`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sent;

/// What becomes of a message the daemon refuses, which also decides when
/// its box clears (ADR 0052).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// It stays at the end of the history, saying why, until the user sends
    /// it again or takes it back into the Composer. Its box clears the
    /// moment it goes, since the history shows it. The Task view's.
    StaysInHistory,
    /// It goes back into the Task's draft. Its box keeps it until the daemon
    /// takes it. The Quick panel's, which shows the question on its own.
    BackToDraft,
}

/// One Task as the Task view shows it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag follows a different request, and they change independently"
)]
pub(crate) struct TaskModel {
    id: TaskId,
    app: Entity<AppState>,
    info: Option<TaskInfo>,
    timeline: Timeline,
    /// The models and slash commands the Task's `claude` offers.
    options: ClaudeOptions,
    /// How full the Task's context window is, once its `claude` has said.
    context_window: Option<ContextWindowUsage>,
    /// The changes that widen what the Task can do and wait for the turn at
    /// work to end.
    waiting: Vec<WaitingChange>,
    /// Who shares the Task with whom.
    sharing: Sharing,
    /// The email addresses of the people in other Accounts typing in the
    /// Task now.
    typing: Vec<String>,
    /// When the daemon is told the user types (see [`TaskModel::composing`]).
    typing_throttle: TypingThrottle,
    /// Why the last invitation or removal failed, until the next one.
    sharing_error: Option<String>,
    /// Whether an invitation or a removal is on its way.
    inviting: bool,
    /// The fingerprints of the Accounts in the Task, read when its
    /// Collaborators panel opens (ADR 0098).
    collaborator_keys: Vec<concierge_client::CollaboratorKey>,
    /// The Task's Published copies and what the Publish panel waits on.
    publishing: publishing::Publishing,
    /// The Task's files that are only on another Machine, by path, with its
    /// name (ADR 0076): they have no preview here.
    elsewhere_files: HashMap<PathBuf, String>,
    /// How many times they were read, so the view knows to list the files
    /// again.
    elsewhere_reads: u64,
    /// Where the read of them stands: one at a time, and one more after it
    /// when the files changed meanwhile.
    outputs_read: Refresh,
    /// Where reading the history again stands, which a changed mapping or a
    /// file that arrived makes necessary: the daemon says where each Output
    /// is when it reads it.
    history_read: Refresh,
    /// The Folders and their places of the Task's Project, as last seen: a
    /// change makes the Outputs be read again.
    project_places: Option<ProjectPlaces>,
    attached: bool,
    /// The daemon has no such Task. It shows the "deleted" screen, not an
    /// error over an empty Task.
    deleted: bool,
    /// How many times the history was read afresh, so the view knows to
    /// lay every row out again.
    rebuilds: u64,
    /// A request that failed, until the next one.
    error: Option<String>,
    /// What the daemon said when it refused a message because the Task has
    /// Folders this Machine hasn't mapped, until a message goes through or a
    /// Folder is mapped. The Composer warns about them whatever its places
    /// say, since the daemon knows better.
    unmapped_refusal: Option<String>,
    sending: bool,
    /// When the user's last message went out, until Claude's first token of
    /// the turn arrives. For the latency log.
    turn_started: Option<Instant>,
    /// Permission requests and Questions answered and not yet resolved by
    /// the daemon.
    answering: HashSet<String>,
    /// The user's answers to the oldest Questions waiting, as far as they
    /// got.
    form: Option<QuestionForm>,
    /// The last answer to the prompt didn't reach Claude; the prompt says
    /// so until the next one goes out.
    answer_failed: bool,
    /// Folders asked to be detached and not yet answered by the daemon.
    detaching: HashSet<PathBuf>,
    /// The Access level asked for and not yet answered by the daemon.
    changing_access: Option<AccessLevel>,
    /// Whether a model change is on its way.
    changing_model: bool,
    /// Whether a change of Harness is on its way.
    changing_harness: bool,
    /// A change of the Account the first message takes the Task to is on
    /// its way.
    changing_account: bool,
    /// Grants asked to be switched and not yet answered by the daemon.
    switching: HashSet<Grant>,
    /// Following gave up; it starts again when the daemon next answers.
    stopped: bool,
    /// The app's connection generation when following last started.
    generation: u64,
    following: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<Sent> for TaskModel {}

impl TaskModel {
    /// The Task `id`, not yet followed; [`TaskModel::follow`] starts.
    pub(crate) fn new(id: TaskId, app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let info = app.read(cx).tasks().get(id).cloned();
        let project_places = info
            .as_ref()
            .and_then(|info| info.project)
            .and_then(|project| app.read(cx).projects().get(project))
            .map(ProjectPlaces::of);
        let watching = cx.observe(&app, |this, app, cx| {
            if this.stopped && app.read(cx).generation() != this.generation {
                this.follow(cx);
            }
            // Mapping a Project's Folder, here or on another Machine, changes
            // where its Task's files are.
            this.check_project_places(cx);
        });
        // A refused message outlives the Task view in the Task's draft, so
        // switching Task doesn't lose it (ADR 0043, 0052).
        let released = cx.on_release(|this: &mut Self, cx| {
            let task = this.id;
            for refused in this.timeline.withdraw_refused() {
                this.app.update(cx, |app, cx| {
                    app.add_back_to_draft(task, &refused.text, refused.attachments, cx);
                });
            }
        });
        Self {
            id,
            app,
            info,
            timeline: Timeline::default(),
            options: ClaudeOptions::default(),
            context_window: None,
            waiting: Vec::new(),
            sharing: Sharing::default(),
            typing: Vec::new(),
            typing_throttle: TypingThrottle::default(),
            sharing_error: None,
            inviting: false,
            collaborator_keys: Vec::new(),
            publishing: publishing::Publishing::default(),
            elsewhere_files: HashMap::new(),
            elsewhere_reads: 0,
            outputs_read: Refresh::Idle,
            history_read: Refresh::Idle,
            project_places,
            attached: false,
            deleted: false,
            rebuilds: 0,
            error: None,
            unmapped_refusal: None,
            sending: false,
            turn_started: None,
            answering: HashSet::new(),
            form: None,
            answer_failed: false,
            detaching: HashSet::new(),
            changing_access: None,
            changing_model: false,
            changing_harness: false,
            changing_account: false,
            switching: HashSet::new(),
            stopped: false,
            generation: 0,
            following: None,
            _subscriptions: [watching, released],
        }
    }

    /// Reads the Task's history and follows everything after it.
    pub(crate) fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.app.read(cx).client().cloned() else {
            return;
        };
        self.generation = self.app.read(cx).generation();
        self.stopped = false;
        let task = self.id;
        let mut feed = self
            .app
            .read(cx)
            .io()
            .forward(move |sender| follow_task(client, task, sender));
        self.following = Some(cx.spawn(async move |this, cx| {
            while let Some(message) = feed.recv().await {
                if this
                    .update(cx, |this, cx| this.receive(message, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// Takes in what following the Task reported.
    pub(crate) fn receive(&mut self, feed: TaskFeed, cx: &mut Context<'_, Self>) {
        match feed {
            TaskFeed::Attached { history, state } => self.attach(history, *state, cx),
            TaskFeed::Update(update) => self.apply_update(update, cx),
            // The Main window says the daemon is gone; the history stays.
            TaskFeed::Disconnected => {}
            TaskFeed::Failed(message) => {
                self.error = Some(message);
                self.stopped = true;
            }
            // Nothing to follow, and nothing to retry when the daemon comes
            // back: a deleted Task stays deleted.
            TaskFeed::Deleted => self.deleted = true,
        }
        self.follow_questions();
        cx.notify();
    }

    /// Takes in the history and the state the updates start from.
    fn attach(&mut self, history: Vec<Entry>, state: TaskState, cx: &mut Context<'_, Self>) {
        self.timeline.reread(history, &state);
        self.options = state.options.clone();
        self.context_window = state.context_window;
        self.waiting.clone_from(&state.waiting);
        self.sharing.clone_from(&state.sharing);
        self.typing.clone_from(&state.typing);
        self.info = Some(state.task);
        self.attached = true;
        self.rebuilds += 1;
        self.error = None;
        self.read_outputs_elsewhere(cx);
        self.attached_again(cx);
    }

    /// Takes in one update to the Task.
    fn apply_update(&mut self, update: Update, cx: &mut Context<'_, Self>) {
        let was_elsewhere = self
            .info
            .as_ref()
            .is_some_and(|info| info.status.is_elsewhere());
        self.note_update(&update, cx);
        self.timeline.apply(update);
        // A turn that ran on another Machine ended: its files came down with
        // it, and the history names them by their paths here.
        if was_elsewhere && !self.is_elsewhere() {
            self.refresh_files(true, cx);
        }
    }

    /// Keeps what `update` says about the Task beside its timeline.
    fn note_update(&mut self, update: &Update, cx: &mut Context<'_, Self>) {
        match update {
            // A file the Task just wrote may be one only another Machine
            // has.
            Update::Entry { entry } if matches!(entry.kind, EntryKind::Output { .. }) => {
                self.read_outputs_elsewhere(cx);
            }
            Update::TaskChanged { task } => {
                let mapped = self
                    .info
                    .as_ref()
                    .is_some_and(|info| info.places != task.places);
                self.info = Some(task.clone());
                // The daemon translates the history's paths with the places.
                if mapped {
                    self.refresh_files(true, cx);
                }
            }
            Update::Status { status } => {
                if let Some(info) = &mut self.info {
                    info.status = status.clone();
                }
            }
            Update::PermissionResolved { request, .. }
            | Update::QuestionResolved { request, .. } => {
                self.answering.remove(request);
            }
            Update::TaskDeleted { .. } => self.deleted = true,
            Update::Text { .. } => {
                if let Some(sent) = self.turn_started.take() {
                    latency::first_token(sent);
                }
            }
            Update::TurnFinished { .. } => {
                self.turn_started = None;
                // Its files may have synced down.
                self.refresh_files(false, cx);
            }
            Update::OptionsChanged { options } => self.options = options.clone(),
            Update::ContextWindowChanged { context_window } => {
                self.context_window = *context_window;
            }
            Update::WaitingChanged { changes } => self.waiting.clone_from(changes),
            Update::SharingChanged { sharing } => {
                self.sharing.clone_from(sharing);
                // Someone joined or left: their fingerprints come with them.
                self.refresh_collaborator_keys(cx);
            }
            Update::TypingChanged { typing } => self.typing.clone_from(typing),
            _ => {}
        }
    }

    /// Stops the turn Claude is working on.
    pub(crate) fn interrupt(&mut self, cx: &mut Context<'_, Self>) {
        let task = self.id;
        self.request(
            cx,
            move |client| async move { client.interrupt(task).await },
            |_, _, _| {},
        );
    }

    /// Answers a permission request with Allow or Deny.
    pub(crate) fn answer(&mut self, request: String, allow: bool, cx: &mut Context<'_, Self>) {
        let answer = if allow {
            PermissionAnswer::Allow
        } else {
            PermissionAnswer::Deny { message: None }
        };
        self.answer_with(request, answer, cx);
    }

    /// Answers a permission request with `answer`.
    pub(crate) fn answer_with(
        &mut self,
        request: String,
        answer: PermissionAnswer,
        cx: &mut Context<'_, Self>,
    ) {
        if self.refuse_held_back(self.outside_session(cx), cx)
            || !self.answering.insert(request.clone())
        {
            return;
        }
        let task = self.id;
        let answered = request.clone();
        self.request(
            cx,
            move |client| async move { client.answer_permission(task, request, answer).await },
            // An accepted answer stays pending until the daemon resolves the
            // request, so the card can't be answered twice.
            move |this, accepted, _| {
                if !accepted {
                    this.answering.remove(&answered);
                }
            },
        );
    }

    /// Whether a Computer use session holds back anything that widens this
    /// Task: its pointer could choose it. The daemon refuses it too.
    pub(crate) fn held_back(&self, cx: &App) -> bool {
        self.app.read(cx).computer_use_session().is_some()
    }

    /// Whether another Task is using the computer, which holds back
    /// answering this Task's permission requests and sending it a message
    /// (the work would start outside the session's Task). The session's own
    /// Task can still do both.
    pub(crate) fn outside_session(&self, cx: &App) -> bool {
        self.app
            .read(cx)
            .computer_use_session()
            .is_some_and(|session| session != self.id)
    }

    /// Says why, and true, when `held_back`; the request doesn't go out.
    fn refuse_held_back(&mut self, held_back: bool, cx: &mut Context<'_, Self>) -> bool {
        if held_back {
            self.error = Some(HELD_BACK.to_owned());
            cx.notify();
        }
        held_back
    }

    /// Runs `call` with the client on the runtime, then `done` here with
    /// whether it succeeded, and keeps the error when it failed.
    fn request<F>(
        &mut self,
        cx: &mut Context<'_, Self>,
        call: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, bool, &mut Context<'_, Self>) + 'static,
    ) where
        F: Future<Output = Result<(), ClientError>> + Send + 'static,
    {
        self.request_with(cx, None, call, done);
    }

    /// [`TaskModel::request`], whose error reads "`failure`: why".
    fn request_failing_with<F>(
        &mut self,
        cx: &mut Context<'_, Self>,
        failure: impl Into<String>,
        call: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, bool, &mut Context<'_, Self>) + 'static,
    ) where
        F: Future<Output = Result<(), ClientError>> + Send + 'static,
    {
        self.request_with(cx, Some(failure.into()), call, done);
    }

    /// [`TaskModel::request`] for a `call` whose error says what failed
    /// itself, prefixed with `failure` when there is one.
    fn request_with<F, E>(
        &mut self,
        cx: &mut Context<'_, Self>,
        failure: Option<String>,
        call: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, bool, &mut Context<'_, Self>) + 'static,
    ) where
        F: Future<Output = Result<(), E>> + Send + 'static,
        E: std::fmt::Display + Send + 'static,
    {
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.error = Some(NOT_CONNECTED.to_owned());
            done(self, false, cx);
            cx.notify();
            return;
        };
        self.error = None;
        let finished = self.app.read(cx).io().run(call(client));
        cx.spawn(async move |this, cx| {
            let finished = finished.await;
            let _gone = this.update(cx, |this, cx| {
                match finished {
                    Some(Ok(())) => done(this, true, cx),
                    Some(Err(error)) => {
                        this.error = Some(match failure {
                            Some(failure) => format!("{failure}. Try again. ({error})"),
                            None => error.to_string(),
                        });
                        done(this, false, cx);
                    }
                    // The runtime is shutting down with the app.
                    None => done(this, false, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Shows the Task's Outputs panel if it is hidden, and hides it if it
    /// is shown. Nothing happens while the Task has no Outputs or Work
    /// files, so a panel isn't hidden before the user has seen it.
    pub(crate) fn toggle_outputs(&mut self, cx: &mut Context<'_, Self>) {
        if !self.timeline.has_files() {
            return;
        }
        let task = self.id;
        self.app.update(cx, |app, cx| app.toggle_outputs(task, cx));
    }

    pub(crate) const fn id(&self) -> TaskId {
        self.id
    }

    /// The app state the Task belongs to.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    pub(crate) const fn info(&self) -> Option<&TaskInfo> {
        self.info.as_ref()
    }

    pub(crate) const fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// Whether another Machine runs a turn in the Task.
    fn is_elsewhere(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| info.status.is_elsewhere())
    }

    /// The Task's files that are only on another Machine, by path, with the
    /// Machine's name.
    pub(crate) const fn elsewhere_files(&self) -> &HashMap<PathBuf, String> {
        &self.elsewhere_files
    }

    /// How many times the files only on another Machine were read.
    pub(crate) const fn elsewhere_reads(&self) -> u64 {
        self.elsewhere_reads
    }

    /// The models and slash commands the Task's `claude` offers.
    pub(crate) const fn options(&self) -> &ClaudeOptions {
        &self.options
    }

    /// How full the Task's context window is, or `None` until its `claude`
    /// has said since the daemon started.
    pub(crate) const fn context_window(&self) -> Option<ContextWindowUsage> {
        self.context_window
    }

    /// The changes that wait for the turn at work to end, oldest first.
    pub(crate) fn waiting(&self) -> &[WaitingChange] {
        &self.waiting
    }

    /// Whether the history has been read.
    pub(crate) const fn is_attached(&self) -> bool {
        self.attached
    }

    /// Whether the daemon has no such Task, because it was deleted.
    pub(crate) const fn is_deleted(&self) -> bool {
        self.deleted
    }

    /// How many times the history was read afresh.
    pub(crate) const fn rebuilds(&self) -> u64 {
        self.rebuilds
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) const fn is_sending(&self) -> bool {
        self.sending
    }

    /// Whether Claude is on a turn: working on it, or waiting for the user
    /// to answer a permission request or Questions in it.
    pub(crate) fn is_on_a_turn(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|info| is_on_a_turn(&info.status))
    }

    /// Whether the history ends with the row that says Claude is at work:
    /// while it is on a turn, and from the moment the user sends a message
    /// until it starts on it.
    pub(crate) fn is_working(&self) -> bool {
        self.is_on_a_turn() || self.timeline.awaits_claude()
    }

    /// Whether the answer to `request` is on its way.
    pub(crate) fn is_answering(&self, request: &str) -> bool {
        self.answering.contains(request)
    }

    /// Whether an Access level change is on its way.
    pub(crate) const fn is_changing_access(&self) -> bool {
        self.changing_access.is_some()
    }

    /// Whether a model change is on its way.
    pub(crate) const fn is_changing_model(&self) -> bool {
        self.changing_model
    }

    /// Whether a change of the Task's Account is on its way.
    pub(crate) const fn is_changing_account(&self) -> bool {
        self.changing_account
    }

    /// Whether a change of the Account, Harness, model or Thinking level is
    /// on its way. No message goes meanwhile: the daemon would take it
    /// between the change's requests, on the old setup (ADR 0088, 0097).
    pub(crate) const fn is_changing_setup(&self) -> bool {
        self.changing_account || self.changing_harness || self.changing_model
    }

    /// Whether `grant` is being switched.
    pub(crate) fn is_switching(&self, grant: Grant) -> bool {
        self.switching.contains(&grant)
    }

    /// Whether the daemon is still detaching `folder`.
    pub(crate) fn is_detaching(&self, folder: &Path) -> bool {
        self.detaching.contains(folder)
    }
}

/// Attaches to `task` and forwards everything that happens to it until
/// nobody listens.
async fn follow_task(client: Client, task: TaskId, sender: UnboundedSender<TaskFeed>) {
    // Waiting on the daemon is cancel safe, so stop the moment nobody
    // listens rather than at the next thing to send.
    tokio::select! {
        () = sender.closed() => {}
        () = pump_task(&client, task, &sender) => {}
    }
}

async fn pump_task(client: &Client, task: TaskId, sender: &UnboundedSender<TaskFeed>) {
    let (history, mut subscription) = match retrying(|| client.attach(task)).await {
        Ok(attached) => attached,
        Err(error) => {
            let _gone = sender.send(failed_feed(&error));
            return;
        }
    };
    let state = Box::new(subscription.state().clone());
    if sender.send(TaskFeed::Attached { history, state }).is_err() {
        return;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(TaskEvent::Update(update)) => TaskFeed::Update(update),
            Ok(TaskEvent::Disconnected) => TaskFeed::Disconnected,
            Ok(TaskEvent::Resubscribed(state)) => {
                let last = state.last_entry;
                match retrying(|| client.history_until(task, last)).await {
                    Ok(history) => TaskFeed::Attached {
                        history,
                        state: Box::new(state),
                    },
                    Err(error) => failed_feed(&error),
                }
            }
            Err(error) => failed_feed(&error),
        };
        let failed = matches!(feed, TaskFeed::Failed(_) | TaskFeed::Deleted);
        if sender.send(feed).is_err() || failed {
            return;
        }
    }
}

/// What following a Task reports when the daemon refuses it: a Task it has
/// no record of is a deleted one, and anything else is an error to show.
fn failed_feed(error: &ClientError) -> TaskFeed {
    match error {
        ClientError::Daemon(failure) if failure.kind == FailureKind::UnknownTask => {
            TaskFeed::Deleted
        }
        other => TaskFeed::Failed(other.to_string()),
    }
}

/// Runs `call` until it succeeds or fails in a way waiting won't fix,
/// pausing longer each time, as the client's own subscriptions do.
pub(crate) async fn retrying<T, F>(mut call: impl FnMut() -> F) -> Result<T, ClientError>
where
    F: Future<Output = Result<T, ClientError>>,
{
    let mut pause = RETRY_START;
    loop {
        match call().await {
            Err(error) if error.is_transient() => {
                tracing::debug!(%error, "the daemon didn't answer; trying again");
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(RETRY_MAX);
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod folder_tests;
mod folders;
mod publishing;
mod question;
mod refresh;
mod sending;
mod settings;
mod sharing;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod tests;
