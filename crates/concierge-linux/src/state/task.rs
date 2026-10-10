//! [`TaskModel`]: the Task open in the Main window, following the daemon's
//! subscription to it.

use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use concierge_client::{
    ClaudeOptions, Client, ClientError, Entry, PermissionAnswer, TaskEvent, TaskInfo, TaskState,
    Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId};
use gpui::{App, Context, Entity, EventEmitter, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::latency;
use crate::model::composer::can_send;
use crate::model::grants::{HELD_BACK, widens_approval};
use crate::model::question::QuestionForm;
use crate::model::timeline::{Timeline, is_on_a_turn};
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::state::folder_chooser::choose_folder;

/// The first pause before asking the daemon again after a transient
/// failure. It doubles up to [`RETRY_MAX`].
const RETRY_START: Duration = Duration::from_millis(200);
const RETRY_MAX: Duration = Duration::from_secs(2);

/// What following a Task reports.
#[derive(Debug)]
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
}

/// The user's message reached the Task's history, so the box it was typed
/// in can be cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sent;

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
    attached: bool,
    /// How many times the history was read afresh, so the view knows to
    /// lay every row out again.
    rebuilds: u64,
    /// A request that failed, until the next one.
    error: Option<String>,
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
    /// Grants asked to be switched and not yet answered by the daemon.
    switching: HashSet<Grant>,
    /// Following gave up; it starts again when the daemon next answers.
    stopped: bool,
    /// The app's connection generation when following last started.
    generation: u64,
    following: Option<Task<()>>,
    _watching: Subscription,
}

impl EventEmitter<Sent> for TaskModel {}

impl TaskModel {
    /// The Task `id`, not yet followed; [`TaskModel::follow`] starts.
    pub(crate) fn new(id: TaskId, app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let info = app.read(cx).tasks().get(id).cloned();
        let watching = cx.observe(&app, |this, app, cx| {
            if this.stopped && app.read(cx).generation() != this.generation {
                this.follow(cx);
            }
        });
        Self {
            id,
            app,
            info,
            timeline: Timeline::default(),
            options: ClaudeOptions::default(),
            attached: false,
            rebuilds: 0,
            error: None,
            sending: false,
            turn_started: None,
            answering: HashSet::new(),
            form: None,
            answer_failed: false,
            detaching: HashSet::new(),
            changing_access: None,
            changing_model: false,
            switching: HashSet::new(),
            stopped: false,
            generation: 0,
            following: None,
            _watching: watching,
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
            TaskFeed::Attached { history, state } => {
                self.timeline = Timeline::new(history, &state);
                self.options = state.options.clone();
                self.info = Some(state.task);
                self.attached = true;
                self.rebuilds += 1;
                self.error = None;
            }
            TaskFeed::Update(update) => {
                match &update {
                    Update::TaskChanged { task } => self.info = Some(task.clone()),
                    Update::Status { status } => {
                        if let Some(info) = &mut self.info {
                            info.status = status.clone();
                        }
                    }
                    Update::PermissionResolved { request, .. }
                    | Update::QuestionResolved { request, .. } => {
                        self.answering.remove(request);
                    }
                    Update::Text { .. } => {
                        if let Some(sent) = self.turn_started.take() {
                            latency::first_token(sent);
                        }
                    }
                    Update::TurnFinished { .. } => self.turn_started = None,
                    Update::OptionsChanged { options } => self.options = options.clone(),
                    _ => {}
                }
                self.timeline.apply(update);
            }
            // The Main window says the daemon is gone; the history stays.
            TaskFeed::Disconnected => {}
            TaskFeed::Failed(message) => {
                self.error = Some(message);
                self.stopped = true;
            }
        }
        self.follow_questions();
        cx.notify();
    }

    /// Sends the user's next message, with `attachments`, which the daemon
    /// copies into the Task's Scratch. The text may be empty when there are
    /// Attachments. Returns whether the message went out: not while another
    /// is on its way, nor with nothing in it, nor while another Task is using
    /// the computer.
    pub(crate) fn send(
        &mut self,
        text: String,
        attachments: Vec<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !can_send(&text, attachments.len(), self.sending)
            || self.refuse_held_back(self.outside_session(cx), cx)
        {
            return false;
        }
        self.sending = true;
        self.turn_started = Some(Instant::now());
        let task = self.id;
        self.request(
            cx,
            move |client| async move { client.send_message(task, text, attachments).await },
            |this, sent, cx| {
                this.sending = false;
                if sent {
                    cx.emit(Sent);
                }
            },
        );
        true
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

    /// Answers a permission request.
    pub(crate) fn answer(&mut self, request: String, allow: bool, cx: &mut Context<'_, Self>) {
        if self.refuse_held_back(self.outside_session(cx), cx)
            || !self.answering.insert(request.clone())
        {
            return;
        }
        let task = self.id;
        let answer = if allow {
            PermissionAnswer::Allow
        } else {
            PermissionAnswer::Deny { message: None }
        };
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

    /// Changes the Task's Approval mode.
    pub(crate) fn set_approval_mode(
        &mut self,
        approval_mode: ApprovalMode,
        cx: &mut Context<'_, Self>,
    ) {
        let current = self.info.as_ref().map(|info| info.approval_mode);
        if current == Some(approval_mode) {
            return;
        }
        let widens = current.is_some_and(|current| widens_approval(current, approval_mode));
        if self.refuse_held_back(widens && self.held_back(cx), cx) {
            return;
        }
        let task = self.id;
        self.request(
            cx,
            move |client| async move { client.set_approval_mode(task, approval_mode).await },
            |_, _, _| {},
        );
    }

    /// Picks the model the Task runs on from its next turn: `None` for
    /// Claude Code's default. The daemon reports the Task again with it.
    pub(crate) fn set_model(&mut self, model: Option<String>, cx: &mut Context<'_, Self>) {
        let current = self.info.as_ref().and_then(|info| info.model.clone());
        if self.changing_model || current == model {
            return;
        }
        self.changing_model = true;
        let task = self.id;
        self.request_failing_with(
            cx,
            "Couldn't change the model",
            move |client| async move { client.set_model(task, model).await },
            |this, _, _| this.changing_model = false,
        );
    }

    /// Changes the Task's Access level. The daemon stops its `claude`,
    /// switches off the Grants the new level doesn't permit, and says so in
    /// the history; a level it can't provide here is refused, and the
    /// refusal shows under the history.
    pub(crate) fn set_access_level(&mut self, access: AccessLevel, cx: &mut Context<'_, Self>) {
        let current = self.info.as_ref().map(|info| info.access);
        if self.changing_access.is_some() || current == Some(access) {
            return;
        }
        let widens = current.is_some_and(|current| access > current);
        if self.refuse_held_back(widens && self.held_back(cx), cx) {
            return;
        }
        self.changing_access = Some(access);
        let task = self.id;
        self.request_failing_with(
            cx,
            format!("Couldn't change the Access level to {access}"),
            move |client| async move { client.set_access_level(task, access).await },
            |this, _, _| this.changing_access = None,
        );
    }

    /// Switches `grant` on or off for the Task. A Grant below its Access
    /// level's floor, or one this machine can't provide, is refused by the
    /// daemon, and the refusal shows under the history.
    pub(crate) fn set_grant(&mut self, grant: Grant, enabled: bool, cx: &mut Context<'_, Self>) {
        let held = self
            .info
            .as_ref()
            .is_some_and(|info| info.grants.contains(&grant));
        if held == enabled
            || self.refuse_held_back(enabled && self.held_back(cx), cx)
            || !self.switching.insert(grant)
        {
            return;
        }
        let task = self.id;
        let verb = if enabled { "on" } else { "off" };
        self.request_failing_with(
            cx,
            format!("Couldn't switch {grant} {verb}"),
            move |client| async move { client.set_grant(task, grant, enabled).await },
            move |this, _, _| {
                this.switching.remove(&grant);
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

    /// Asks for a Folder, then attaches it to the Task. Not while a Computer
    /// use session runs: a Folder widens what the Task reaches.
    pub(crate) fn attach_folder(&mut self, cx: &mut Context<'_, Self>) {
        if self.refuse_held_back(self.held_back(cx), cx) {
            return;
        }
        if self.app.read(cx).client().is_none() {
            self.error = Some(NOT_CONNECTED.to_owned());
            cx.notify();
            return;
        }
        self.choose_and_attach(cx);
    }

    /// Opens the Folder chooser and sends the Folder it returns.
    fn choose_and_attach(&mut self, cx: &mut Context<'_, Self>) {
        self.error = None;
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| match chosen {
                // A session may have started while the chooser was open.
                Ok(Some(_)) if this.refuse_held_back(this.held_back(cx), cx) => {}
                Ok(Some(folder)) => {
                    let task = this.id;
                    this.request_failing_with(
                        cx,
                        "Couldn't attach the Folder",
                        move |client| async move { client.attach_folder(task, folder).await },
                        |_, _, _| {},
                    );
                }
                Ok(None) => {}
                Err(error) => {
                    this.error = Some(error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Takes `folder` away from the Task. The Task view follows the daemon,
    /// which reports the Task again without it. A Folder already being
    /// detached is left alone.
    pub(crate) fn detach_folder(&mut self, folder: PathBuf, cx: &mut Context<'_, Self>) {
        if !self.detaching.insert(folder.clone()) {
            return;
        }
        let task = self.id;
        let detached = folder.clone();
        self.request_failing_with(
            cx,
            "Couldn't detach the Folder",
            move |client| async move { client.detach_folder(task, folder).await },
            move |this, _, _| {
                this.detaching.remove(&detached);
            },
        );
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

    fn request_with<F>(
        &mut self,
        cx: &mut Context<'_, Self>,
        failure: Option<String>,
        call: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, bool, &mut Context<'_, Self>) + 'static,
    ) where
        F: Future<Output = Result<(), ClientError>> + Send + 'static,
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
                            Some(failure) => format!("{failure}: {error}"),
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
    /// is shown. Nothing happens while the Task has no Outputs, so a panel
    /// isn't hidden before the user has seen it.
    pub(crate) fn toggle_outputs(&mut self, cx: &mut Context<'_, Self>) {
        if self.timeline.outputs().is_empty() {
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

    /// The models and slash commands the Task's `claude` offers.
    pub(crate) const fn options(&self) -> &ClaudeOptions {
        &self.options
    }

    /// Whether the history has been read.
    pub(crate) const fn is_attached(&self) -> bool {
        self.attached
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
            let _gone = sender.send(TaskFeed::Failed(error.to_string()));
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
                    Err(error) => TaskFeed::Failed(error.to_string()),
                }
            }
            Err(error) => TaskFeed::Failed(error.to_string()),
        };
        let failed = matches!(feed, TaskFeed::Failed(_));
        if sender.send(feed).is_err() || failed {
            return;
        }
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

mod question;
#[cfg(test)]
mod tests;
