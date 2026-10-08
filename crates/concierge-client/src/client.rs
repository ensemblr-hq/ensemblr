//! [`Client`]: every request the daemon answers, as an async method.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_core::{AccessLevel, ApprovalMode, AutomationId, Grant, ProjectId, TaskId};
use concierge_protocol::{
    AutomationInfo, AutomationSpec, ClaudeStatus, Entry, EntryId, GrantStatus, HistoryCursor,
    HistoryPage, OutputInfo, PermissionAnswer, ProjectInfo, Request, Response, RunInfo, SearchHit,
    TaskInfo, TaskState, default_socket_path,
};

use crate::connection::Connection;
use crate::error::ClientError;
use crate::subscription::{Live, TaskListSubscription, TaskSubscription};

/// How many entries each history request asks for.
const HISTORY_PAGE: u32 = 500;

/// A client of the daemon. Cheap to clone; clones share one connection.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

struct Inner {
    socket: PathBuf,
    name: String,
    connection: tokio::sync::Mutex<Option<Arc<Connection>>>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("socket", &self.inner.socket)
            .field("name", &self.inner.name)
            .finish_non_exhaustive()
    }
}

// Choosing a Task's Access level.
impl Client {
    /// Starts a new Task at `access`, in `project` if one is given, with
    /// `folders` attached. Its `claude` starts with the first message.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Project, a Folder isn't a directory,
    /// or `access` needs a sandbox this machine can't run.
    pub async fn create_task_at(
        &self,
        access: AccessLevel,
        approval_mode: ApprovalMode,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_holding(access, approval_mode, project, folders, Vec::new())
            .await
    }

    /// Starts a new Task like [`Client::create_task_at`], with `grants`
    /// switched on from the start.
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_at`], and a Grant that `access`
    /// doesn't permit fails with
    /// [`FailureKind::GrantNeedsHigherAccess`](concierge_protocol::FailureKind::GrantNeedsHigherAccess).
    pub async fn create_task_holding(
        &self,
        access: AccessLevel,
        approval_mode: ApprovalMode,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
        grants: Vec<Grant>,
    ) -> Result<TaskInfo, ClientError> {
        match self
            .request(Request::CreateTask {
                access,
                approval_mode,
                project,
                folders,
                grants,
            })
            .await?
        {
            Response::Task { task } => Ok(task),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Switches `grant` on or off for `task`. Its `claude` stops, and the
    /// next message starts it again with the new Grants, resuming the same
    /// Claude Code session.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// Grant the Task's Access level doesn't permit fails with
    /// [`FailureKind::GrantNeedsHigherAccess`](concierge_protocol::FailureKind::GrantNeedsHigherAccess).
    pub async fn set_grant(
        &self,
        task: TaskId,
        grant: Grant,
        enabled: bool,
    ) -> Result<(), ClientError> {
        self.done(Request::SetGrant {
            task,
            grant,
            enabled,
        })
        .await
    }

    /// Whether each Grant can work on this machine.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// Grant that can't work here is an `Ok` answer.
    pub async fn check_grants(&self) -> Result<Vec<GrantStatus>, ClientError> {
        match self.request(Request::CheckGrants).await? {
            Response::Grants { statuses } => Ok(statuses),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Changes `task`'s Access level. Its `claude` stops, and the next
    /// message starts it again at the new level, resuming the same Claude
    /// Code session.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_access_level(
        &self,
        task: TaskId,
        access: AccessLevel,
    ) -> Result<(), ClientError> {
        self.done(Request::SetAccessLevel { task, access }).await
    }
}

impl Client {
    /// Connects to the daemon at `socket`, introducing this client as
    /// `name` (`concierge-cli 0.1.0`, say) for the daemon's log.
    ///
    /// # Errors
    ///
    /// [`ClientError::Unreachable`] when the daemon isn't running,
    /// [`ClientError::Incompatible`] when it speaks another protocol
    /// version, and [`ClientError::Handshake`] when whatever answers isn't
    /// a Concierge daemon.
    pub async fn connect(
        socket: impl Into<PathBuf>,
        name: impl Into<String>,
    ) -> Result<Self, ClientError> {
        let client = Self {
            inner: Arc::new(Inner {
                socket: socket.into(),
                name: name.into(),
                connection: tokio::sync::Mutex::default(),
            }),
        };
        client.connection().await?;
        Ok(client)
    }

    /// Connects to the daemon at its usual socket; see
    /// [`default_socket_path`].
    ///
    /// # Errors
    ///
    /// [`ClientError::NoSocket`] when there's no socket path, and the
    /// errors of [`Client::connect`].
    pub async fn connect_default(name: impl Into<String>) -> Result<Self, ClientError> {
        Self::connect(default_socket_path()?, name).await
    }

    /// The socket this client connects to.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.inner.socket
    }

    /// Every Task, the most recently active first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_tasks(&self, archived: bool) -> Result<Vec<TaskInfo>, ClientError> {
        match self.request(Request::ListTasks { archived }).await? {
            Response::Tasks { tasks } => Ok(tasks),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Starts a new Task at Full access, in no Project and with no
    /// Folders. Its `claude` starts with the first message.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn create_task(&self, approval_mode: ApprovalMode) -> Result<TaskInfo, ClientError> {
        self.create_task_with(approval_mode, None, Vec::new()).await
    }

    /// Starts a new Task at Full access, in `project` if one is given, with
    /// `folders` attached. [`Client::create_task_at`] picks the Access
    /// level.
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_at`].
    pub async fn create_task_with(
        &self,
        approval_mode: ApprovalMode,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_at(AccessLevel::FullAccess, approval_mode, project, folders)
            .await
    }

    /// Attaches the Folder at `path` to `task`. Its `claude` gets it from
    /// the next message on.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because `path` isn't a directory.
    pub async fn attach_folder(
        &self,
        task: TaskId,
        path: impl Into<PathBuf>,
    ) -> Result<(), ClientError> {
        self.done(Request::AttachFolder {
            task,
            path: path.into(),
        })
        .await
    }

    /// Detaches the Folder at `path` from `task`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Folder isn't attached to the Task itself.
    pub async fn detach_folder(
        &self,
        task: TaskId,
        path: impl Into<PathBuf>,
    ) -> Result<(), ClientError> {
        self.done(Request::DetachFolder {
            task,
            path: path.into(),
        })
        .await
    }

    /// The files `task` created or changed, by path: its file list.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn outputs(&self, task: TaskId) -> Result<Vec<OutputInfo>, ClientError> {
        match self.request(Request::Outputs { task }).await? {
            Response::Outputs { outputs } => Ok(outputs),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Every Project, by name.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_projects(&self) -> Result<Vec<ProjectInfo>, ClientError> {
        match self.request(Request::ListProjects).await? {
            Response::Projects { projects } => Ok(projects),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Makes a Project called `name` with `folders` attached.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the name is blank.
    pub async fn create_project(
        &self,
        name: impl Into<String>,
        folders: Vec<PathBuf>,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::CreateProject {
            name: name.into(),
            folders,
        })
        .await
    }

    /// Renames `project`. Its Memory stays with it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn rename_project(
        &self,
        project: ProjectId,
        name: impl Into<String>,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::RenameProject {
            project,
            name: name.into(),
        })
        .await
    }

    /// Attaches the Folder at `path` to `project`, for every Task in it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn attach_project_folder(
        &self,
        project: ProjectId,
        path: impl Into<PathBuf>,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::AttachProjectFolder {
            project,
            path: path.into(),
        })
        .await
    }

    /// Detaches the Folder at `path` from `project`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn detach_project_folder(
        &self,
        project: ProjectId,
        path: impl Into<PathBuf>,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::DetachProjectFolder {
            project,
            path: path.into(),
        })
        .await
    }

    /// Where `project`'s Instructions file is, made empty if it wasn't
    /// there, for the user to open in their editor.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn open_instructions(&self, project: ProjectId) -> Result<PathBuf, ClientError> {
        match self.request(Request::OpenInstructions { project }).await? {
            Response::Instructions { path } => Ok(path),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends the user's next message to `task`. Returns once it's in the
    /// Task's history; what Claude makes of it arrives through a
    /// subscription.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Task is archived.
    pub async fn send_message(
        &self,
        task: TaskId,
        text: impl Into<String>,
    ) -> Result<(), ClientError> {
        self.done(Request::SendMessage {
            task,
            text: text.into(),
        })
        .await
    }

    /// Stops the turn `task` is working on.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn interrupt(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::Interrupt { task }).await
    }

    /// Answers one of `task`'s permission requests.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the request was already answered.
    pub async fn answer_permission(
        &self,
        task: TaskId,
        request: impl Into<String>,
        answer: PermissionAnswer,
    ) -> Result<(), ClientError> {
        self.done(Request::AnswerPermission {
            task,
            request: request.into(),
            answer,
        })
        .await
    }

    /// Changes `task`'s Approval mode.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_approval_mode(
        &self,
        task: TaskId,
        approval_mode: ApprovalMode,
    ) -> Result<(), ClientError> {
        self.done(Request::SetApprovalMode {
            task,
            approval_mode,
        })
        .await
    }

    /// Archives `task`, stopping its `claude` if it runs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn archive(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::Archive { task }).await
    }

    /// Brings `task` back from the archive.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn unarchive(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::Unarchive { task }).await
    }

    /// A page of `task`'s history, newest first, ending just before
    /// `before`, or at the newest entry when it's `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn history(
        &self,
        task: TaskId,
        before: Option<HistoryCursor>,
        limit: u32,
    ) -> Result<HistoryPage, ClientError> {
        match self
            .request(Request::History {
                task,
                before,
                limit,
            })
            .await?
        {
            Response::History { page } => Ok(page),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `task`'s history up to and including `last`, oldest first: what a
    /// view shows before the updates of a subscription whose
    /// [`TaskState::last_entry`] is `last`. Empty when `last` is `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, and
    /// [`ClientError::Unexpected`] when `last` isn't in the history.
    pub async fn history_until(
        &self,
        task: TaskId,
        last: Option<EntryId>,
    ) -> Result<Vec<Entry>, ClientError> {
        let Some(last) = last else {
            return Ok(Vec::new());
        };
        let mut entries = Vec::new();
        let mut reached = false;
        let mut before = None;
        loop {
            let page = self.history(task, before, HISTORY_PAGE).await?;
            for entry in page.entries {
                reached |= entry.id == last;
                // Entries newer than `last` arrive as updates instead.
                if reached {
                    entries.push(entry);
                }
            }
            match page.older {
                Some(older) => before = Some(older),
                None => break,
            }
        }
        if !reached {
            return Err(ClientError::Unexpected);
        }
        entries.reverse();
        Ok(entries)
    }

    /// Subscribes to `task`: its state now, then every change.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Task.
    pub async fn subscribe_task(&self, task: TaskId) -> Result<TaskSubscription, ClientError> {
        let (live, state) = self.open_task_subscription(task).await?;
        Ok(TaskSubscription::new(self.clone(), task, live, state))
    }

    /// Follows `task`: its history so far, oldest first, and a subscription
    /// to everything after. Together they hold every entry once.
    ///
    /// # Errors
    ///
    /// As [`Client::subscribe_task`].
    pub async fn attach(
        &self,
        task: TaskId,
    ) -> Result<(Vec<Entry>, TaskSubscription), ClientError> {
        let subscription = self.subscribe_task(task).await?;
        let history = self
            .history_until(task, subscription.state().last_entry)
            .await?;
        Ok((history, subscription))
    }

    /// Subscribes to the Task list: every Task now, then each one that
    /// changes.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_task_list(&self) -> Result<TaskListSubscription, ClientError> {
        let (live, tasks) = self.open_task_list_subscription().await?;
        Ok(TaskListSubscription::new(self.clone(), live, tasks))
    }

    pub(crate) async fn open_task_subscription(
        &self,
        task: TaskId,
    ) -> Result<(Live, TaskState), ClientError> {
        let connection = self.connection().await?;
        let (id, response, updates) = connection
            .subscribe(Request::SubscribeTask { task })
            .await?;
        let live = Live::new(connection, id, updates);
        match response {
            Response::TaskSubscribed { state } => Ok((live, state)),
            _ => Err(ClientError::Unexpected),
        }
    }

    pub(crate) async fn open_task_list_subscription(
        &self,
    ) -> Result<(Live, Vec<TaskInfo>), ClientError> {
        let connection = self.connection().await?;
        let (id, response, updates) = connection.subscribe(Request::SubscribeTaskList).await?;
        let live = Live::new(connection, id, updates);
        match response {
            Response::TaskListSubscribed { tasks } => Ok((live, tasks)),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The open connection, or a new one if it dropped.
    pub(crate) async fn connection(&self) -> Result<Arc<Connection>, ClientError> {
        let mut slot = self.inner.connection.lock().await;
        if let Some(connection) = slot.as_ref()
            && !connection.is_closed()
        {
            return Ok(Arc::clone(connection));
        }
        let connection = Arc::new(Connection::open(&self.inner.socket, &self.inner.name).await?);
        *slot = Some(Arc::clone(&connection));
        Ok(connection)
    }

    async fn request(&self, request: Request) -> Result<Response, ClientError> {
        self.connection().await?.request(request).await
    }

    async fn project(&self, request: Request) -> Result<ProjectInfo, ClientError> {
        match self.request(request).await? {
            Response::Project { project } => Ok(project),
            _ => Err(ClientError::Unexpected),
        }
    }

    pub(crate) async fn done(&self, request: Request) -> Result<(), ClientError> {
        match self.request(request).await? {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }
}

// The daemon itself: which build it is, and restarting it.
impl Client {
    /// The version of the daemon this client talks to (`0.1.0`), as it said
    /// in its welcome. The protocol matching doesn't make the daemon the
    /// same build as this client's program: a UI updated under a running
    /// daemon compares the two to tell the user to restart it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn daemon_version(&self) -> Result<String, ClientError> {
        Ok(self.connection().await?.daemon_version().to_owned())
    }

    /// Asks the daemon to restart so an upgraded binary replaces it. Without
    /// `now` it waits until no Task is working or waiting for an answer;
    /// with `now` it stops at once, interrupting the turns in progress,
    /// which resume on the next message. Returns how many Tasks the daemon
    /// waits for, zero when it stops at once.
    ///
    /// A systemd user unit or a launchd agent starts it again; nothing
    /// brings back a daemon that nobody supervises.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn restart_daemon(&self, now: bool) -> Result<u32, ClientError> {
        match self.request(Request::RestartWhenIdle { now }).await? {
            Response::Restarting { waiting } => Ok(waiting),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Withdraws a restart that still waits for Tasks to finish.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn cancel_daemon_restart(&self) -> Result<(), ClientError> {
        self.done(Request::CancelRestart).await
    }

    /// The restart that was asked for and hasn't happened yet, by any
    /// client: `Some` with how many Tasks it waits for now (zero when it is
    /// about to happen), or `None` when none is pending. A client that
    /// connects while a restart waits shows it with this.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn daemon_restart_status(&self) -> Result<Option<u32>, ClientError> {
        match self.request(Request::RestartStatus).await? {
            Response::Restarting { waiting } => Ok(Some(waiting)),
            Response::Done => Ok(None),
            _ => Err(ClientError::Unexpected),
        }
    }
}

// Questions about everything the daemon keeps rather than one Task.
impl Client {
    /// Searches every Task's history. Returns the best matches first, at
    /// most `limit` of them (the daemon caps it). A query with no
    /// searchable words matches nothing.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn search(
        &self,
        query: impl Into<String>,
        limit: u32,
    ) -> Result<Vec<SearchHit>, ClientError> {
        let request = Request::Search {
            query: query.into(),
            limit,
        };
        match self.request(request).await? {
            Response::SearchResults { hits } => Ok(hits),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks whether the user's `claude` is installed and logged in, so Tasks
    /// can run.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// `claude` that is missing or logged out is an `Ok` answer.
    pub async fn check_claude(&self) -> Result<ClaudeStatus, ClientError> {
        match self.request(Request::CheckClaude).await? {
            Response::Claude { status } => Ok(status),
            _ => Err(ClientError::Unexpected),
        }
    }
}

// Automations and their Runs.
impl Client {
    /// Every Automation, by name.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_automations(&self) -> Result<Vec<AutomationInfo>, ClientError> {
        match self.request(Request::ListAutomations).await? {
            Response::Automations { automations } => Ok(automations),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Makes an Automation. Its Home machine is the daemon's Machine, and a
    /// webhook Trigger gets a secret the daemon makes up.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the name is blank, the schedule isn't a cron
    /// expression, a Folder isn't a directory, or a Grant needs a higher
    /// Access level.
    pub async fn create_automation(
        &self,
        spec: AutomationSpec,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::CreateAutomation { spec }).await
    }

    /// Replaces what the user edits in `automation`. A webhook keeps its
    /// secret unless the Trigger changed kind.
    ///
    /// # Errors
    ///
    /// As [`Client::create_automation`], and when there's no such
    /// Automation.
    pub async fn update_automation(
        &self,
        automation: AutomationId,
        spec: AutomationSpec,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::UpdateAutomation { automation, spec })
            .await
    }

    /// Deletes `automation`. Its Runs, and the Tasks they are, stay.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation.
    pub async fn delete_automation(&self, automation: AutomationId) -> Result<(), ClientError> {
        self.done(Request::DeleteAutomation { automation }).await
    }

    /// Makes up a new secret for `automation`'s webhook, so the old one
    /// stops working.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation or it has no webhook.
    pub async fn rotate_webhook_secret(
        &self,
        automation: AutomationId,
    ) -> Result<AutomationInfo, ClientError> {
        self.automation(Request::RotateWebhookSecret { automation })
            .await
    }

    /// The latest `limit` Runs of `automation`, newest first (the daemon
    /// caps `limit`). A deleted Automation's Runs are still there.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn automation_runs(
        &self,
        automation: AutomationId,
        limit: u32,
    ) -> Result<Vec<RunInfo>, ClientError> {
        match self
            .request(Request::AutomationRuns { automation, limit })
            .await?
        {
            Response::Runs { runs } => Ok(runs),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// "Run now": starts a Run of `automation`, whatever its Trigger is.
    /// The Run's Task has the prompt when this returns.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Automation.
    pub async fn run_automation_now(
        &self,
        automation: AutomationId,
    ) -> Result<RunInfo, ClientError> {
        self.run(Request::RunAutomationNow { automation }).await
    }

    /// The terminal-command Trigger: starts a Run of `automation` if its
    /// Trigger is the terminal command.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Automation starts from something else.
    pub async fn trigger_automation(
        &self,
        automation: AutomationId,
    ) -> Result<RunInfo, ClientError> {
        self.run(Request::TriggerAutomation { automation }).await
    }

    async fn automation(&self, request: Request) -> Result<AutomationInfo, ClientError> {
        match self.request(request).await? {
            Response::Automation { automation } => Ok(*automation),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn run(&self, request: Request) -> Result<RunInfo, ClientError> {
        match self.request(request).await? {
            Response::Run { run } => Ok(run),
            _ => Err(ClientError::Unexpected),
        }
    }
}
