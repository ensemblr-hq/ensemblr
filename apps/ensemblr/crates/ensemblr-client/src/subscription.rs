//! Subscriptions that survive a dropped connection, as Concierge's.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::{ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{
    ProjectInfo, RequestId, SessionChange, SessionSummary, SessionView, Update, WorkspaceDetail,
    WorkspaceSummary,
};
use tokio::sync::mpsc;
use tokio::time::sleep;

use crate::client::Client;
use crate::connection::Connection;
use crate::error::ClientError;

/// The first wait before reconnecting. It doubles up to [`RETRY_MAX`].
const RETRY_START: Duration = Duration::from_millis(100);
const RETRY_MAX: Duration = Duration::from_secs(2);

/// A subscription on an open connection. Dropping it ends the
/// subscription.
pub(crate) struct Live {
    connection: Arc<Connection>,
    id: RequestId,
    updates: mpsc::Receiver<Update>,
}

impl Live {
    pub(crate) const fn new(
        connection: Arc<Connection>,
        id: RequestId,
        updates: mpsc::Receiver<Update>,
    ) -> Self {
        Self {
            connection,
            id,
            updates,
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.connection.end(self.id);
    }
}

/// Waits a growing pause between attempts while `open` fails in a way
/// waiting can fix.
async fn reopen<T, F>(mut open: impl FnMut() -> F) -> Result<T, ClientError>
where
    F: Future<Output = Result<T, ClientError>>,
{
    let mut pause = RETRY_START;
    loop {
        match open().await {
            Err(error) if error.is_transient() => {
                tracing::debug!(%error, "the daemon is still unreachable");
                sleep(pause).await;
                pause = (pause * 2).min(RETRY_MAX);
            }
            opened => return opened,
        }
    }
}

/// What a [`WorkspacesSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspacesEvent {
    /// A Project was added or changed.
    ProjectChanged(ProjectInfo),
    /// A Project was removed.
    ProjectRemoved(ProjectId),
    /// A Workspace was created or changed.
    WorkspaceChanged(WorkspaceSummary),
    /// A Workspace was deleted.
    WorkspaceRemoved(WorkspaceId),
    /// Sessions were opened or changed: each one's latest summary.
    SessionsChanged(Vec<SessionSummary>),
    /// The connection dropped, or this client fell too far behind the
    /// updates. The next call to [`WorkspacesSubscription::next`]
    /// subscribes again.
    Disconnected,
    /// The subscription is back after a dropped connection, starting from
    /// everything as it is now.
    Resubscribed {
        /// Every Project.
        projects: Vec<ProjectInfo>,
        /// Every Workspace, live and archived.
        workspaces: Vec<WorkspaceSummary>,
        /// Every Session.
        sessions: Vec<SessionSummary>,
    },
}

/// Follows every Project and Workspace summary. Dropping it ends the
/// subscription.
pub struct WorkspacesSubscription {
    client: Client,
    live: Option<Live>,
    projects: Vec<ProjectInfo>,
    workspaces: Vec<WorkspaceSummary>,
    sessions: Vec<SessionSummary>,
}

impl fmt::Debug for WorkspacesSubscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkspacesSubscription")
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl WorkspacesSubscription {
    pub(crate) const fn new(
        client: Client,
        live: Live,
        projects: Vec<ProjectInfo>,
        workspaces: Vec<WorkspaceSummary>,
        sessions: Vec<SessionSummary>,
    ) -> Self {
        Self {
            client,
            live: Some(live),
            projects,
            workspaces,
            sessions,
        }
    }

    /// Every Project when the subscription last started.
    #[must_use]
    pub fn projects(&self) -> &[ProjectInfo] {
        &self.projects
    }

    /// Every Workspace when the subscription last started.
    #[must_use]
    pub fn workspaces(&self) -> &[WorkspaceSummary] {
        &self.workspaces
    }

    /// Every Session when the subscription last started.
    #[must_use]
    pub fn sessions(&self) -> &[SessionSummary] {
        &self.sessions
    }

    /// The next change. After a [`WorkspacesEvent::Disconnected`], it waits
    /// for the daemon to come back, retrying with a growing pause, and then
    /// reports [`WorkspacesEvent::Resubscribed`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix, such as a daemon that now
    /// speaks another protocol version.
    pub async fn next(&mut self) -> Result<WorkspacesEvent, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.updates.recv().await {
                match update {
                    Update::ProjectChanged { project } => {
                        return Ok(WorkspacesEvent::ProjectChanged(project));
                    }
                    Update::ProjectRemoved { project } => {
                        return Ok(WorkspacesEvent::ProjectRemoved(project));
                    }
                    Update::WorkspaceChanged { summary } => {
                        return Ok(WorkspacesEvent::WorkspaceChanged(summary));
                    }
                    Update::WorkspaceRemoved { workspace } => {
                        return Ok(WorkspacesEvent::WorkspaceRemoved(workspace));
                    }
                    Update::SessionsChanged { sessions } => {
                        return Ok(WorkspacesEvent::SessionsChanged(sessions));
                    }
                    Update::Detail { .. }
                    | Update::SessionChanges { .. }
                    | Update::SessionResync { .. } => {}
                }
            }
            self.live = None;
            return Ok(WorkspacesEvent::Disconnected);
        }
        let (live, projects, workspaces, sessions) =
            reopen(|| self.client.open_workspaces_subscription()).await?;
        self.live = Some(live);
        self.projects.clone_from(&projects);
        self.workspaces.clone_from(&workspaces);
        self.sessions.clone_from(&sessions);
        Ok(WorkspacesEvent::Resubscribed {
            projects,
            workspaces,
            sessions,
        })
    }
}

/// What a [`WorkspaceSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceEvent {
    /// The Workspace changed; this is all of it, as it is now.
    Changed(Box<WorkspaceDetail>),
    /// The Workspace was deleted, which ends the subscription. A further
    /// [`WorkspaceSubscription::next`] fails.
    Removed,
    /// The connection dropped, or this client fell too far behind the
    /// updates. The next call to [`WorkspaceSubscription::next`] subscribes
    /// again.
    Disconnected,
    /// The subscription is back after a dropped connection, starting from
    /// the Workspace as it is now.
    Resubscribed(Box<WorkspaceDetail>),
}

/// Follows one Workspace's detail; while it does, the Workspace is open.
/// Dropping it ends the subscription.
pub struct WorkspaceSubscription {
    client: Client,
    workspace: WorkspaceId,
    live: Option<Live>,
    detail: Box<WorkspaceDetail>,
}

impl fmt::Debug for WorkspaceSubscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkspaceSubscription")
            .field("workspace", &self.workspace)
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl WorkspaceSubscription {
    pub(crate) const fn new(
        client: Client,
        workspace: WorkspaceId,
        live: Live,
        detail: Box<WorkspaceDetail>,
    ) -> Self {
        Self {
            client,
            workspace,
            live: Some(live),
            detail,
        }
    }

    /// The Workspace.
    #[must_use]
    pub const fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    /// The Workspace when the subscription last started.
    #[must_use]
    pub fn detail(&self) -> &WorkspaceDetail {
        &self.detail
    }

    /// The next change, reconnecting like [`WorkspacesSubscription::next`].
    /// Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix: the Workspace is gone, or
    /// the daemon now speaks another protocol version.
    pub async fn next(&mut self) -> Result<WorkspaceEvent, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.updates.recv().await {
                match update {
                    Update::Detail { detail } => return Ok(WorkspaceEvent::Changed(detail)),
                    Update::WorkspaceRemoved { .. } => {
                        self.live = None;
                        return Ok(WorkspaceEvent::Removed);
                    }
                    _ => {}
                }
            }
            self.live = None;
            return Ok(WorkspaceEvent::Disconnected);
        }
        let workspace = self.workspace;
        let (live, detail) = reopen(|| self.client.open_workspace_subscription(workspace)).await?;
        self.live = Some(live);
        self.detail.clone_from(&detail);
        Ok(WorkspaceEvent::Resubscribed(detail))
    }
}

/// What a [`SessionSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// What changed since the last frame, in order.
    Changes(Vec<SessionChange>),
    /// This client fell behind: the Session as it is now, holding every
    /// change it missed. Changes that follow build on it.
    Resync(Box<SessionView>),
    /// The connection dropped, or this client fell too far behind the
    /// updates. The next call to [`SessionSubscription::next`] subscribes
    /// again.
    Disconnected,
    /// The subscription is back after a dropped connection, starting from
    /// the Session as it is now.
    Resubscribed(Box<SessionView>),
}

/// Follows one Session in full. Dropping it ends the subscription.
pub struct SessionSubscription {
    client: Client,
    session: SessionId,
    live: Option<Live>,
    view: Box<SessionView>,
}

impl fmt::Debug for SessionSubscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionSubscription")
            .field("session", &self.session)
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl SessionSubscription {
    pub(crate) const fn new(
        client: Client,
        session: SessionId,
        live: Live,
        view: Box<SessionView>,
    ) -> Self {
        Self {
            client,
            session,
            live: Some(live),
            view,
        }
    }

    /// The Session.
    #[must_use]
    pub const fn session(&self) -> SessionId {
        self.session
    }

    /// The Session when the subscription last started.
    #[must_use]
    pub fn view(&self) -> &SessionView {
        &self.view
    }

    /// The next frame of changes, reconnecting like
    /// [`WorkspacesSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix: the Session is gone, or the
    /// daemon now speaks another protocol version.
    pub async fn next(&mut self) -> Result<SessionEvent, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.updates.recv().await {
                match update {
                    Update::SessionChanges { changes } => {
                        return Ok(SessionEvent::Changes(changes));
                    }
                    Update::SessionResync { view } => return Ok(SessionEvent::Resync(view)),
                    _ => {}
                }
            }
            self.live = None;
            return Ok(SessionEvent::Disconnected);
        }
        let session = self.session;
        let (live, view) = reopen(|| self.client.open_session_subscription(session)).await?;
        self.live = Some(live);
        self.view.clone_from(&view);
        Ok(SessionEvent::Resubscribed(view))
    }
}
