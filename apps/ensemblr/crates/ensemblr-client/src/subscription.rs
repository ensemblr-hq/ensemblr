//! Subscriptions that survive a dropped connection, as Concierge's.

use crate::client::Client;
pub(crate) use crate::connection::Live;
use crate::error::ClientError;
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{
    AutomationHost, AutomationList, AutomationUpdate, HarnessInfo, ProjectInfo, SessionChange,
    SessionSummary, SessionView, Update, WorkspaceDetail, WorkspaceSummary,
};
use ensemblr_socket::Step;
use std::fmt;

/// What a [`WorkspacesSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "transient subscription events keep summaries inline without allocating for every update"
)]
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
    /// A Harness's readiness or the models one offers changed: every Harness
    /// as it is now. Ask for the models again with `Client::list_models`.
    HarnessesChanged(Vec<HarnessInfo>),
    /// The daemon's Fleet list changed: ask `fleet_view` again.
    FleetChanged,
    /// A Project's automations changed (ADR 0250): the list as it is now.
    AutomationsChanged(AutomationList),
    /// Who runs automations changed (ADR 0276): as it is now.
    AutomationHostChanged(Box<AutomationHost>),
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
        /// Every Harness.
        harnesses: Vec<HarnessInfo>,
    },
}

/// Everything a summaries subscription starts from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Summaries {
    pub(crate) projects: Vec<ProjectInfo>,
    pub(crate) workspaces: Vec<WorkspaceSummary>,
    pub(crate) sessions: Vec<SessionSummary>,
    pub(crate) harnesses: Vec<HarnessInfo>,
}

/// Follows every Project and Workspace summary. Dropping it ends the
/// subscription.
pub struct WorkspacesSubscription {
    client: Client,
    live: Live,
    start: Summaries,
}

impl fmt::Debug for WorkspacesSubscription {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkspacesSubscription")
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl WorkspacesSubscription {
    /// Owns `live` with its `client`, identity and opening state until dropped.
    pub(crate) const fn new(client: Client, live: Live, start: Summaries) -> Self {
        Self {
            client,
            live,
            start,
        }
    }

    /// Every Project when the subscription last started.
    #[must_use]
    pub fn projects(&self) -> &[ProjectInfo] {
        &self.start.projects
    }

    /// Every Workspace when the subscription last started.
    #[must_use]
    pub fn workspaces(&self) -> &[WorkspaceSummary] {
        &self.start.workspaces
    }

    /// Every Session when the subscription last started.
    #[must_use]
    pub fn sessions(&self) -> &[SessionSummary] {
        &self.start.sessions
    }

    /// Every Harness when the subscription last started.
    #[must_use]
    pub fn harnesses(&self) -> &[HarnessInfo] {
        &self.start.harnesses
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
        let client = &self.client;
        loop {
            let update = match self
                .live
                .follow(
                    &mut self.start,
                    || client.open_workspaces_subscription(),
                    ClientError::is_transient,
                )
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(WorkspacesEvent::Disconnected),
                Step::Resubscribed(state) => {
                    let Summaries {
                        projects,
                        workspaces,
                        sessions,
                        harnesses,
                    } = state;
                    return Ok(WorkspacesEvent::Resubscribed {
                        projects,
                        workspaces,
                        sessions,
                        harnesses,
                    });
                }
            };
            match update {
                Update::ProjectChanged { project } => {
                    return Ok(WorkspacesEvent::ProjectChanged(project));
                }
                Update::ProjectRemoved { project } => {
                    return Ok(WorkspacesEvent::ProjectRemoved(project));
                }
                Update::WorkspaceChanged { summary } => {
                    return Ok(WorkspacesEvent::WorkspaceChanged(*summary));
                }
                Update::WorkspaceRemoved { workspace } => {
                    return Ok(WorkspacesEvent::WorkspaceRemoved(workspace));
                }
                Update::SessionsChanged { sessions } => {
                    return Ok(WorkspacesEvent::SessionsChanged(sessions));
                }
                Update::HarnessesChanged { harnesses } => {
                    return Ok(WorkspacesEvent::HarnessesChanged(harnesses));
                }
                Update::FleetChanged => return Ok(WorkspacesEvent::FleetChanged),
                Update::Automation(AutomationUpdate::Changed(list)) => {
                    return Ok(WorkspacesEvent::AutomationsChanged(list));
                }
                Update::Automation(AutomationUpdate::Host(host)) => {
                    return Ok(WorkspacesEvent::AutomationHostChanged(Box::new(host)));
                }
                Update::Detail { .. }
                | Update::SessionChanges { .. }
                | Update::SessionResync { .. }
                | Update::TerminalFrame { .. }
                | Update::Agent(_)
                | Update::Control(_)
                | Update::Integrations(_)
                | Update::Memory(_)
                | Update::Review(_)
                | Update::Settings(_) => {}
            }
        }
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
    live: Live,
    detail: Box<WorkspaceDetail>,
}

impl fmt::Debug for WorkspaceSubscription {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkspaceSubscription")
            .field("workspace", &self.workspace)
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl WorkspaceSubscription {
    /// Owns `live` with its `client`, identity and opening state until dropped.
    pub(crate) const fn new(
        client: Client,
        workspace: WorkspaceId,
        live: Live,
        detail: Box<WorkspaceDetail>,
    ) -> Self {
        Self {
            client,
            workspace,
            live,
            detail,
        }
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
        let client = &self.client;
        let workspace = self.workspace;
        loop {
            let update = match self
                .live
                .follow(
                    &mut self.detail,
                    || client.open_workspace_subscription(workspace),
                    ClientError::is_transient,
                )
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(WorkspaceEvent::Disconnected),
                Step::Resubscribed(state) => {
                    return Ok(WorkspaceEvent::Resubscribed(state));
                }
            };
            match update {
                Update::Detail { detail } => return Ok(WorkspaceEvent::Changed(detail)),
                Update::WorkspaceRemoved { .. } => {
                    self.live.end();
                    return Ok(WorkspaceEvent::Removed);
                }
                _ => {}
            }
        }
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
    live: Live,
    view: Box<SessionView>,
}

impl fmt::Debug for SessionSubscription {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionSubscription")
            .field("session", &self.session)
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl SessionSubscription {
    /// Owns `live` with its `client`, identity and opening state until dropped.
    pub(crate) const fn new(
        client: Client,
        session: SessionId,
        live: Live,
        view: Box<SessionView>,
    ) -> Self {
        Self {
            client,
            session,
            live,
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
        let client = &self.client;
        let session = self.session;
        loop {
            let update = match self
                .live
                .follow(
                    &mut self.view,
                    || client.open_session_subscription(session),
                    ClientError::is_transient,
                )
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(SessionEvent::Disconnected),
                Step::Resubscribed(state) => {
                    return Ok(SessionEvent::Resubscribed(state));
                }
            };
            match update {
                Update::SessionChanges { changes } => {
                    return Ok(SessionEvent::Changes(changes));
                }
                Update::SessionResync { view } => return Ok(SessionEvent::Resync(view)),
                _ => {}
            }
        }
    }
}
