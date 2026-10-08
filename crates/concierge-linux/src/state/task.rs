//! [`TaskModel`]: the Task open in the Main window, following the daemon's
//! subscription to it.

use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use concierge_client::{
    Client, ClientError, Entry, PermissionAnswer, TaskEvent, TaskInfo, TaskState, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId};
use gpui::{Context, Entity, EventEmitter, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::latency;
use crate::model::timeline::Timeline;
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
pub(crate) struct TaskModel {
    id: TaskId,
    app: Entity<AppState>,
    info: Option<TaskInfo>,
    timeline: Timeline,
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
    /// Permission requests answered and not yet resolved by the daemon.
    answering: HashSet<String>,
    /// Folders asked to be detached and not yet answered by the daemon.
    detaching: HashSet<PathBuf>,
    /// The Access level asked for and not yet answered by the daemon.
    changing_access: Option<AccessLevel>,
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
            attached: false,
            rebuilds: 0,
            error: None,
            sending: false,
            turn_started: None,
            answering: HashSet::new(),
            detaching: HashSet::new(),
            changing_access: None,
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
                    Update::PermissionResolved { request, .. } => {
                        self.answering.remove(request);
                    }
                    Update::Text { .. } => {
                        if let Some(sent) = self.turn_started.take() {
                            latency::first_token(sent);
                        }
                    }
                    Update::TurnFinished { .. } => self.turn_started = None,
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
        cx.notify();
    }

    /// Sends the user's next message.
    pub(crate) fn send(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if text.trim().is_empty() || self.sending {
            return;
        }
        self.sending = true;
        self.turn_started = Some(Instant::now());
        let task = self.id;
        self.request(
            cx,
            move |client| async move { client.send_message(task, text).await },
            |this, sent, cx| {
                this.sending = false;
                if sent {
                    cx.emit(Sent);
                }
            },
        );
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
        if !self.answering.insert(request.clone()) {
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
        if self.info.as_ref().map(|info| info.approval_mode) == Some(approval_mode) {
            return;
        }
        let task = self.id;
        self.request(
            cx,
            move |client| async move { client.set_approval_mode(task, approval_mode).await },
            |_, _, _| {},
        );
    }

    /// Changes the Task's Access level. The daemon stops its `claude`,
    /// switches off the Grants the new level doesn't permit, and says so in
    /// the history; a level it can't provide here is refused, and the
    /// refusal shows under the history.
    pub(crate) fn set_access_level(&mut self, access: AccessLevel, cx: &mut Context<'_, Self>) {
        if self.changing_access.is_some()
            || self.info.as_ref().map(|info| info.access) == Some(access)
        {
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
        if held == enabled || !self.switching.insert(grant) {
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

    /// Asks for a Folder, then attaches it to the Task.
    pub(crate) fn attach_folder(&mut self, cx: &mut Context<'_, Self>) {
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

    /// Whether the answer to `request` is on its way.
    pub(crate) fn is_answering(&self, request: &str) -> bool {
        self.answering.contains(request)
    }

    /// Whether an Access level change is on its way.
    pub(crate) const fn is_changing_access(&self) -> bool {
        self.changing_access.is_some()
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_client::{
        Author, Entry, EntryId, EntryKind, PermissionPrompt, Resolution, TaskInfo, TaskState,
        TaskStatus, Update,
    };
    use concierge_core::{AccessLevel, ApprovalMode, Grant, MachineId, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use serde_json::json;
    use tokio::runtime::Runtime;

    use super::{TaskFeed, TaskModel};
    use crate::model::timeline::Item;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};
    use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

    fn info(status: TaskStatus) -> TaskInfo {
        TaskInfo {
            id: TASK.parse::<TaskId>().unwrap(),
            title: Some("Notes".to_owned()),
            archived: false,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            status,
            created: 0,
            last_activity: 0,
        }
    }

    fn message(sequence: u64, author: Author, text: &str) -> Entry {
        Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence,
            },
            at: sequence,
            kind: EntryKind::Message {
                author,
                text: text.to_owned(),
            },
        }
    }

    fn prompt(request: &str) -> PermissionPrompt {
        PermissionPrompt {
            request: request.to_owned(),
            tool: "Write".to_owned(),
            display_name: None,
            description: Some("Write notes.md".to_owned()),
            input: "{}".to_owned(),
            reason: None,
            blocked_path: Some("/home/me/notes.md".to_owned()),
        }
    }

    /// A Task model with no daemon behind it, already attached to a Task
    /// whose history holds one message from the user.
    fn attached(cx: &mut TestAppContext) -> (Entity<TaskModel>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|_| AppState::new(io));
        let id = TASK.parse::<TaskId>().unwrap();
        let model = cx.new(|cx| TaskModel::new(id, app, cx));
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: vec![message(1, Author::User, "Draft my notes")],
                    state: Box::new(TaskState {
                        task: info(TaskStatus::Working),
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                    }),
                },
                cx,
            );
        });
        (model, runtime)
    }

    #[gpui::test]
    fn claudes_answer_streams_in_then_settles_into_a_message(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Update(Update::Text {
                    delta: "Sure".to_owned(),
                }),
                cx,
            );
        });
        model.read_with(cx, |model, _| {
            assert_eq!(model.timeline().partial(), Some("Sure"));
        });

        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Update(Update::Entry {
                    entry: message(2, Author::Claude, "Sure, here they are."),
                }),
                cx,
            );
            model.receive(
                TaskFeed::Update(Update::Status {
                    status: TaskStatus::Idle,
                }),
                cx,
            );
        });

        model.read_with(cx, |model, _| {
            assert_eq!(model.timeline().partial(), None);
            assert_eq!(
                model.timeline().items().last(),
                Some(&Item::Message {
                    author: Author::Claude,
                    text: "Sure, here they are.".to_owned(),
                })
            );
            assert_eq!(
                model.info().map(|info| &info.status),
                Some(&TaskStatus::Idle)
            );
        });
    }

    #[gpui::test]
    fn a_permission_card_shows_until_the_request_is_answered(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Update(Update::PermissionRequested {
                    prompt: prompt("r1"),
                }),
                cx,
            );
        });
        model.read_with(cx, |model, _| {
            assert_eq!(model.timeline().prompts().len(), 1);
        });

        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Update(Update::PermissionResolved {
                    request: "r1".to_owned(),
                    resolution: Resolution::Allowed,
                }),
                cx,
            );
        });
        model.read_with(cx, |model, _| {
            assert_eq!(model.timeline().prompts(), []);
        });
    }

    #[gpui::test]
    fn an_answer_stays_pending_until_the_daemon_resolves_the_request(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, |model, cx| {
            model.answering.insert("r1".to_owned());
            model.receive(
                TaskFeed::Update(Update::PermissionResolved {
                    request: "r1".to_owned(),
                    resolution: Resolution::Allowed,
                }),
                cx,
            );
        });

        model.read_with(cx, |model, _| assert!(!model.is_answering("r1")));
    }

    #[gpui::test]
    fn an_answer_that_didnt_reach_the_daemon_can_be_given_again(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, |model, cx| model.answer("r1".to_owned(), true, cx));

        model.read_with(cx, |model, _| {
            assert!(!model.is_answering("r1"));
            assert!(model.error().is_some());
        });
    }

    #[gpui::test]
    fn reading_the_history_again_is_counted_so_the_view_lays_it_out_afresh(
        cx: &mut TestAppContext,
    ) {
        let (model, _runtime) = attached(cx);
        let before = model.read_with(cx, |model, _| model.rebuilds());

        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: vec![message(1, Author::User, "Draft my notes")],
                    state: Box::new(TaskState {
                        task: info(TaskStatus::Idle),
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                    }),
                },
                cx,
            );
        });

        assert_eq!(model.read_with(cx, |model, _| model.rebuilds()), before + 1);
    }

    #[gpui::test]
    fn the_header_follows_the_tasks_title_and_approval_mode(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Update(Update::TaskChanged {
                    task: TaskInfo {
                        title: Some("Meeting notes".to_owned()),
                        approval_mode: ApprovalMode::Auto,
                        ..info(TaskStatus::Idle)
                    },
                }),
                cx,
            );
        });

        model.read_with(cx, |model, _| {
            let info = model.info().unwrap();
            assert_eq!(info.title.as_deref(), Some("Meeting notes"));
            assert_eq!(info.approval_mode, ApprovalMode::Auto);
        });
    }

    #[gpui::test]
    fn sending_without_the_daemon_says_so_and_keeps_nothing_pending(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, |model, cx| model.send("Hello".to_owned(), cx));

        model.read_with(cx, |model, _| {
            assert!(!model.is_sending());
            assert_eq!(model.error(), Some(NOT_CONNECTED));
        });
    }

    #[gpui::test]
    fn a_task_that_cant_be_followed_keeps_its_history_and_says_why(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, |model, cx| {
            model.receive(TaskFeed::Failed("No Task has that id.".to_owned()), cx);
        });

        model.read_with(cx, |model, _| {
            assert_eq!(model.error(), Some("No Task has that id."));
            assert_eq!(model.timeline().items().len(), 1);
        });
    }

    #[gpui::test]
    fn a_cancelled_folder_chooser_attaches_nothing_and_says_nothing(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, TaskModel::choose_and_attach);
        cx.run_until_parked();
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.directories && !options.files && !options.multiple);
            None
        });
        cx.run_until_parked();

        model.read_with(cx, |model, _| assert_eq!(model.error(), None));
    }

    #[gpui::test]
    fn attaching_a_folder_without_the_daemon_opens_no_chooser_and_says_so(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, TaskModel::attach_folder);
        cx.run_until_parked();

        assert!(!cx.did_prompt_for_paths());
        model.read_with(cx, |model, _| {
            assert_eq!(model.error(), Some(NOT_CONNECTED));
        });
    }

    #[gpui::test]
    fn a_folder_chosen_after_the_daemon_went_away_says_so(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);

        model.update(cx, TaskModel::choose_and_attach);
        cx.run_until_parked();
        cx.simulate_path_prompt_response(|_| Some(vec!["/home/me/Invoices".into()]));
        cx.run_until_parked();

        model.read_with(cx, |model, _| {
            assert_eq!(model.error(), Some(NOT_CONNECTED));
        });
    }

    #[gpui::test]
    fn a_folder_already_being_detached_is_not_detached_again(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);
        let folder = PathBuf::from("/home/me/Invoices");
        model.update(cx, |model, _| {
            model.detaching.insert(folder.clone());
        });

        model.update(cx, |model, cx| model.detach_folder(folder.clone(), cx));

        // A second request would have reached for the missing daemon.
        model.read_with(cx, |model, _| {
            assert_eq!(model.error(), None);
            assert!(model.is_detaching(&folder));
        });
    }

    #[gpui::test]
    fn a_detach_that_didnt_reach_the_daemon_can_be_asked_again(cx: &mut TestAppContext) {
        let (model, _runtime) = attached(cx);
        let folder = PathBuf::from("/home/me/Invoices");

        model.update(cx, |model, cx| model.detach_folder(folder.clone(), cx));

        model.read_with(cx, |model, _| {
            assert!(!model.is_detaching(&folder));
            assert_eq!(model.error(), Some(NOT_CONNECTED));
        });
    }

    /// A Task model whose app reached `fake`, attached to a Task at Home
    /// access with no Grants.
    fn connected(fake: &FakeDaemon, cx: &mut TestAppContext) -> (Entity<TaskModel>, Runtime) {
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|_| AppState::new(io));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
        let id = TASK.parse::<TaskId>().unwrap();
        let model = cx.new(|cx| TaskModel::new(id, app, cx));
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: Vec::new(),
                    state: Box::new(TaskState {
                        task: TaskInfo {
                            access: AccessLevel::HomeAccess,
                            ..info(TaskStatus::Idle)
                        },
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                    }),
                },
                cx,
            );
        });
        (model, runtime)
    }

    #[gpui::test]
    fn a_grant_the_daemon_refuses_says_why_and_can_be_asked_again(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("set_grant") => refused(
                "grant_needs_higher_access",
                "Computer use needs Full access or higher, and this Task has Home access",
            ),
            _ => refused("unsupported", "not in this test"),
        });
        let (model, _runtime) = connected(&fake, cx);

        model.update(cx, |model, cx| {
            model.set_grant(Grant::ComputerUse, true, cx);
            model.set_grant(Grant::ComputerUse, true, cx);
        });
        model.read_with(cx, |model, _| {
            assert!(model.is_switching(Grant::ComputerUse));
        });
        wait_until(cx, |cx| {
            model.read_with(cx, |model, _| !model.is_switching(Grant::ComputerUse))
        });

        model.read_with(cx, |model, _| {
            assert_eq!(
                model.error(),
                Some(
                    "Couldn't switch Computer use on: Computer use needs Full access or higher, \
                     and this Task has Home access"
                )
            );
        });
        assert_eq!(
            fake.requests("set_grant"),
            [json!({"type": "set_grant", "task": TASK, "grant": "computer_use", "enabled": true})]
        );
    }

    #[gpui::test]
    fn a_new_access_level_goes_to_the_daemon_once(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("set_access_level") => done(),
            _ => refused("unsupported", "not in this test"),
        });
        let (model, _runtime) = connected(&fake, cx);

        model.update(cx, |model, cx| {
            model.set_access_level(AccessLevel::HomeAccess, cx);
            model.set_access_level(AccessLevel::FullAccess, cx);
            model.set_access_level(AccessLevel::FullAccess, cx);
        });
        wait_until(cx, |cx| {
            model.read_with(cx, |model, _| !model.is_changing_access())
        });

        model.read_with(cx, |model, _| assert_eq!(model.error(), None));
        assert_eq!(
            fake.requests("set_access_level"),
            [json!({"type": "set_access_level", "task": TASK, "access": "full_access"})]
        );
    }
}
