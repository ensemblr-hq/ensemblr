//! [`Client`]: every request the daemon answers, as an async method.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::automation::pickup::PickupSettings;
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::settings::{Infisical, Scripts};
use ensemblr_core::{BoardColumn, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    BranchInfo, DaemonStatus, IssueInfo, NewWorkspace, Notice, ProjectInfo, PullRequestInfo,
    Request, Response, WorkspaceDetail, WorkspaceSummary,
};

use crate::connection::Connection;
use crate::dial::{Dial, SocketDial};
use crate::error::ClientError;
use crate::subscription::{Live, Summaries, WorkspaceSubscription, WorkspacesSubscription};

/// A client of the daemon. Cheap to clone; clones share one connection,
/// which the next call opens again when it drops.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
    pinned: Option<Arc<Connection>>,
}

struct Inner {
    /// How to reach the daemon, dialed again each time the connection drops.
    route: Arc<dyn Dial>,
    /// The socket, when the route is one.
    socket: Option<PathBuf>,
    name: String,
    offer_cutover_review: bool,
    connection: tokio::sync::Mutex<Option<Arc<Connection>>>,
}

impl Client {
    /// Whether `other` is this client or one of its clones, so it shares
    /// this one's connection; a client made again for a redial isn't.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("route", &self.inner.route.describe())
            .field("name", &self.inner.name)
            .finish_non_exhaustive()
    }
}

/// A Workspace after a change, with what went differently from what was
/// asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    /// The Workspace as it is now.
    pub summary: WorkspaceSummary,
    /// What went differently, in order.
    pub notices: Vec<Notice>,
}

/// A Workspace that was archived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archived {
    /// The Workspace as it is now.
    pub summary: WorkspaceSummary,
    /// How many bytes removing its worktree freed.
    pub bytes_reclaimed: u64,
    /// What went differently, in order.
    pub notices: Vec<Notice>,
}

impl Client {
    /// Connects to the daemon at `socket`, introducing this client as
    /// `name` (`ensemblr-cli 0.1.0`, say) for the daemon's log. It doesn't
    /// start a daemon; [`crate::connect_or_start`] does.
    ///
    /// # Errors
    ///
    /// [`ClientError::Unreachable`] when the daemon isn't running,
    /// [`ClientError::Incompatible`] when it speaks another protocol
    /// version, and [`ClientError::Handshake`] when whatever answers isn't
    /// an Ensemblr daemon. Developer clients refuse protected sockets.
    pub async fn connect(
        socket: impl Into<PathBuf>,
        name: impl Into<String>,
    ) -> Result<Self, ClientError> {
        Self::connect_local(socket.into(), name.into(), false).await
    }

    /// Connects to a local `socket` as `name`, with an optional cutover offer.
    /// Returns the connected client or the same errors as [`Self::connect`].
    pub(crate) async fn connect_local(
        socket: PathBuf,
        name: String,
        offer_cutover_review: bool,
    ) -> Result<Self, ClientError> {
        Self::open(
            Arc::new(SocketDial {
                socket: socket.clone(),
            }),
            Some(socket),
            name,
            offer_cutover_review,
        )
        .await
    }

    /// Connects through any route: another Machine over SSH, say (ADR
    /// 0193). The route is dialed again each time the connection drops.
    ///
    /// # Errors
    ///
    /// [`ClientError::Unreachable`] when the route is a socket nobody
    /// listens on, [`ClientError::Unroutable`] when another route fails,
    /// [`ClientError::Incompatible`] when the daemon speaks another
    /// protocol version, and [`ClientError::Handshake`] when whatever
    /// answers isn't an Ensemblr daemon.
    pub async fn dial(route: Arc<dyn Dial>, name: impl Into<String>) -> Result<Self, ClientError> {
        Self::open(route, None, name.into(), false).await
    }

    /// Opens the named client's route, retaining the optional local socket
    /// and cutover opt-in for reconnects, or returns the connection failure.
    async fn open(
        route: Arc<dyn Dial>,
        socket: Option<PathBuf>,
        name: String,
        offer_cutover_review: bool,
    ) -> Result<Self, ClientError> {
        let inner = Inner {
            route,
            socket,
            name,
            offer_cutover_review,
            connection: tokio::sync::Mutex::default(),
        };
        let client = Self {
            pinned: None,
            inner: Arc::new(inner),
        };
        let _open = client.connection().await?;
        Ok(client)
    }

    /// The socket this client connects to; `None` when its route isn't one.
    #[must_use]
    pub fn socket(&self) -> Option<&Path> {
        self.inner.socket.as_deref()
    }

    /// What the route reaches, for rows in the app and the CLI's errors: a
    /// socket's path, `ssh://user@host`.
    #[must_use]
    pub fn route(&self) -> String {
        self.inner.route.describe()
    }

    /// The version of the daemon this client talks to (`0.1.0`), as it said
    /// in its welcome.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn daemon_version(&self) -> Result<String, ClientError> {
        Ok(self.connection().await?.daemon_version().to_owned())
    }

    /// The daemon's version, process and places.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn status(&self) -> Result<DaemonStatus, ClientError> {
        match self.request(Request::Status).await? {
            Response::Status { status } => Ok(status),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the daemon to stop, and waits until it has closed this
    /// connection. It may still be removing its socket.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn stop(&self) -> Result<(), ClientError> {
        let connection = self.connection().await?;
        match connection.request(Request::Stop).await? {
            Response::Done => {}
            _ => return Err(ClientError::Unexpected),
        }
        connection.ended().await;
        Ok(())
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

    /// Opens the checkout at `path` as a Project, in place; opening it
    /// again returns the same Project.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn add_project(&self, path: impl Into<PathBuf>) -> Result<ProjectInfo, ClientError> {
        let request = Request::AddProject { path: path.into() };
        self.project(request).await
    }

    /// Opens `repository`, a GitHub `owner/repo` or a URL, under the root's
    /// `repos/` and returns the Project. Reuses a matching checkout or clones it with `gh`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn clone_project(
        &self,
        repository: impl Into<String>,
    ) -> Result<ProjectInfo, ClientError> {
        let request = Request::CloneProject {
            repository: repository.into(),
            destination: None,
        };
        self.project(request).await
    }

    /// Forgets a Project with no live Workspaces; its files stay.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn remove_project(&self, project: ProjectId) -> Result<(), ClientError> {
        self.done(Request::RemoveProject { project }).await
    }

    /// `project`'s local and remote-tracking branches, as its checkout has
    /// them without fetching: the one a new Workspace cuts from first, then
    /// the newest tip first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_branches(&self, project: ProjectId) -> Result<Vec<BranchInfo>, ClientError> {
        match self.request(Request::ListBranches { project }).await? {
            Response::Branches { branches } => Ok(branches),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `project`'s open pull requests, from `gh`, the most recently updated
    /// first; merged and closed ones too when `every_state`; only what
    /// GitHub's search finds for `search` unless it is empty.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, or
    /// `gh` can't list them.
    pub async fn list_pull_requests(
        &self,
        project: ProjectId,
        every_state: bool,
        search: String,
    ) -> Result<Vec<PullRequestInfo>, ClientError> {
        match self
            .request(Request::ListPullRequests {
                project,
                every_state,
                search,
            })
            .await?
        {
            Response::PullRequests { pull_requests } => Ok(pull_requests),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `project`'s GitHub issues, open and closed, assigned or not, that
    /// GitHub's search finds for `search` (empty: every one), from `gh`,
    /// the most recently updated first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, or
    /// `gh` can't list them.
    pub async fn list_issues(
        &self,
        project: ProjectId,
        search: String,
    ) -> Result<Vec<IssueInfo>, ClientError> {
        match self
            .request(Request::ListIssues { project, search })
            .await?
        {
            Response::Issues { issues } => Ok(issues),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Workspaces, of `project` or of all, live or archived, by Project and
    /// then name.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_workspaces(
        &self,
        project: Option<ProjectId>,
        archived: bool,
    ) -> Result<Vec<WorkspaceSummary>, ClientError> {
        match self
            .request(Request::ListWorkspaces { project, archived })
            .await?
        {
            Response::Workspaces { workspaces } => Ok(workspaces),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Creates a Workspace.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn create_workspace(&self, new: NewWorkspace) -> Result<Changed, ClientError> {
        self.changed(Request::CreateWorkspace(new)).await
    }

    /// Renames a Workspace, its branch, or both. A user rename stops all
    /// automatic naming.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn rename_workspace(
        &self,
        workspace: WorkspaceId,
        name: Option<String>,
        branch: Option<String>,
    ) -> Result<Changed, ClientError> {
        let request = Request::RenameWorkspace {
            workspace,
            name,
            branch,
        };
        self.changed(request).await
    }

    /// Names a Workspace provisionally from its first prompt, if it is
    /// still nameable.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn propose_name(
        &self,
        workspace: WorkspaceId,
        prompt: impl Into<String>,
    ) -> Result<Changed, ClientError> {
        let request = Request::ProposeName {
            workspace,
            prompt: prompt.into(),
        };
        self.changed(request).await
    }

    /// Moves a Workspace to a Board column, before the card `before` or
    /// at the column's end.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_column(
        &self,
        workspace: WorkspaceId,
        column: BoardColumn,
        before: Option<WorkspaceId>,
    ) -> Result<Changed, ClientError> {
        self.changed(Request::SetColumn {
            workspace,
            column,
            before,
        })
        .await
    }

    /// Pins or unpins a Workspace.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_pinned(
        &self,
        workspace: WorkspaceId,
        pinned: bool,
    ) -> Result<Changed, ClientError> {
        self.changed(Request::SetPinned { workspace, pinned }).await
    }

    /// Sets a Workspace's Base branch: what its diff compares against and a
    /// new pull request opens into. Its worktree stays as it is.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: the
    /// branch isn't there, or it is the Workspace's own.
    pub async fn set_base(
        &self,
        workspace: WorkspaceId,
        base: String,
    ) -> Result<Changed, ClientError> {
        self.changed(Request::SetBase { workspace, base }).await
    }

    /// Archives a Workspace: keeps its work and removes its worktree.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn archive_workspace(&self, workspace: WorkspaceId) -> Result<Archived, ClientError> {
        match self
            .request(Request::ArchiveWorkspace { workspace })
            .await?
        {
            Response::Archived {
                summary,
                bytes_reclaimed,
                notices,
            } => Ok(Archived {
                summary,
                bytes_reclaimed,
                notices,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Puts an archived Workspace's worktree back.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn restore_workspace(&self, workspace: WorkspaceId) -> Result<Changed, ClientError> {
        self.changed(Request::RestoreWorkspace { workspace }).await
    }

    /// Moves a Workspace whose pull request merged onto a numbered
    /// successor branch (ADR 0156).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn continue_workspace(&self, workspace: WorkspaceId) -> Result<Changed, ClientError> {
        self.changed(Request::ContinueWorkspace { workspace }).await
    }

    /// Sets the archived `workspace`'s lock to `locked` and returns its updated summary.
    ///
    /// # Errors
    ///
    /// Returns a connection or daemon failure, including when the Workspace is live.
    pub async fn set_locked(
        &self,
        workspace: WorkspaceId,
        locked: bool,
    ) -> Result<Changed, ClientError> {
        self.changed(Request::SetLocked { workspace, locked }).await
    }

    /// Deletes the `workspace` selected in bulk while it is archived and unlocked.
    ///
    /// # Errors
    ///
    /// Returns a connection or daemon failure, including when the Workspace is locked or live.
    pub async fn delete_unlocked_workspace(
        &self,
        workspace: WorkspaceId,
    ) -> Result<(), ClientError> {
        self.done(Request::DeleteUnlockedWorkspace { workspace })
            .await
    }

    /// Deletes a Workspace for good: its archive, worktree, cut branch and
    /// record.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn delete_workspace(&self, workspace: WorkspaceId) -> Result<(), ClientError> {
        self.done(Request::DeleteWorkspace { workspace }).await
    }

    /// Deletes only an untouched Workspace; a changed one returns `WorkspaceTouched`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon refuses or cannot be reached.
    pub async fn delete_untouched_workspace(
        &self,
        workspace: WorkspaceId,
    ) -> Result<(), ClientError> {
        self.done(Request::DeleteUntouchedWorkspace { workspace })
            .await
    }

    /// Writes `[scripts]` into the live Workspace's
    /// `.ensemblr/settings.toml`, keeping every other byte.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn write_scripts(
        &self,
        workspace: WorkspaceId,
        scripts: Scripts,
    ) -> Result<Changed, ClientError> {
        self.changed(Request::WriteScripts { workspace, scripts })
            .await
    }

    /// Writes `[infisical]` into the live Workspace's
    /// `.ensemblr/settings.toml`, or removes it with `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn write_infisical(
        &self,
        workspace: WorkspaceId,
        infisical: Option<Infisical>,
    ) -> Result<Changed, ClientError> {
        let request = Request::WriteInfisical {
            workspace,
            infisical,
        };
        self.changed(request).await
    }

    /// Writes the pickup blocks and scope lists `next` into the live
    /// Workspace's `.ensemblr/settings.toml`, keeping every other byte. `was`
    /// is what the file held when the user started.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn write_pickup(
        &self,
        workspace: WorkspaceId,
        was: PickupSettings,
        next: PickupSettings,
    ) -> Result<Changed, ClientError> {
        let request = Request::WritePickup {
            workspace,
            was,
            next,
        };
        self.changed(request).await
    }

    /// Sets or clears one of the user's personal overrides for a Project,
    /// kept on this Machine only.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_personal_setting(
        &self,
        project: ProjectId,
        setting: PersonalSetting,
    ) -> Result<(), ClientError> {
        self.done(Request::SetPersonalSetting { project, setting })
            .await
    }
}

/// Subscriptions, and the plumbing every request goes through.
impl Client {
    /// Follows every Project, Workspace and Session summary. The
    /// subscription survives a dropped connection; see
    /// [`WorkspacesSubscription::next`].
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_workspaces(&self) -> Result<WorkspacesSubscription, ClientError> {
        let (live, start) = self.open_workspaces_subscription().await?;
        Ok(WorkspacesSubscription::new(self.clone(), live, start))
    }

    /// Follows one Workspace's detail. The first subscriber opens it: its
    /// watcher starts, and its setup script runs unless nothing it depends
    /// on changed.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_workspace(
        &self,
        workspace: WorkspaceId,
    ) -> Result<WorkspaceSubscription, ClientError> {
        let (live, detail) = self.open_workspace_subscription(workspace).await?;
        Ok(WorkspaceSubscription::new(
            self.clone(),
            workspace,
            live,
            detail,
        ))
    }

    /// Opens a summaries subscription on the current connection.
    pub(crate) async fn open_workspaces_subscription(
        &self,
    ) -> Result<(Live, Summaries), ClientError> {
        self.open_subscription(Request::SubscribeWorkspaces, |response| match response {
            Response::WorkspacesSubscribed {
                projects,
                workspaces,
                sessions,
                harnesses,
            } => Some(Summaries {
                projects,
                workspaces,
                sessions,
                harnesses,
            }),
            _ => None,
        })
        .await
    }

    /// Opens a detail subscription on the current connection.
    pub(crate) async fn open_workspace_subscription(
        &self,
        workspace: WorkspaceId,
    ) -> Result<(Live, Box<WorkspaceDetail>), ClientError> {
        self.open_subscription(
            Request::SubscribeWorkspace { workspace },
            |response| match response {
                Response::WorkspaceSubscribed { detail } => Some(detail),
                _ => None,
            },
        )
        .await
    }

    /// Opens the subscription `request` asks for on the current
    /// connection, with what `opened` takes from its answer. Returns its owned
    /// route and projected state, or a connection, refusal or projection error.
    pub(crate) async fn open_subscription<T>(
        &self,
        request: Request,
        opened: impl FnOnce(Response) -> Option<T>,
    ) -> Result<(Live, T), ClientError> {
        self.connection().await?.subscribe(request, opened).await
    }

    /// Pins update requests to the same daemon connection as their first snapshot.
    ///
    /// # Errors
    ///
    /// The current connection could not be opened.
    pub async fn pin_update_connection(&self) -> Result<Self, ClientError> {
        Ok(Self {
            inner: self.inner.clone(),
            pinned: Some(self.connection().await?),
        })
    }

    /// Whether closing this connection also ends its update subscription.
    pub(crate) const fn updates_pinned(&self) -> bool {
        self.pinned.is_some()
    }

    /// Returns the open connection, or checks and dials the socket again.
    pub(crate) async fn connection(&self) -> Result<Arc<Connection>, ClientError> {
        if let Some(connection) = &self.pinned {
            return Ok(connection.clone());
        }
        let mut slot = self.inner.connection.lock().await;
        if let Some(open) = slot.as_ref().filter(|connection| !connection.is_closed()) {
            return Ok(Arc::clone(open));
        }
        if let Some(socket) = self.socket() {
            ensemblr_protocol::places::check_socket(socket)?;
        }
        let opened = Connection::open(
            self.inner.route.as_ref(),
            &self.inner.name,
            self.inner.offer_cutover_review,
        )
        .await?;
        Ok(Arc::clone(slot.insert(Arc::new(opened))))
    }

    pub(crate) async fn request(&self, request: Request) -> Result<Response, ClientError> {
        self.connection().await?.request(request).await
    }

    pub(crate) async fn done(&self, request: Request) -> Result<(), ClientError> {
        match self.request(request).await? {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn project(&self, request: Request) -> Result<ProjectInfo, ClientError> {
        match self.request(request).await? {
            Response::Project { project } => Ok(project),
            _ => Err(ClientError::Unexpected),
        }
    }

    pub(crate) async fn changed(&self, request: Request) -> Result<Changed, ClientError> {
        match self.request(request).await? {
            Response::Workspace { summary, notices } => Ok(Changed { summary, notices }),
            _ => Err(ClientError::Unexpected),
        }
    }
}
