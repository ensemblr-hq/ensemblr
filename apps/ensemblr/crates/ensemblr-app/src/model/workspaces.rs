//! Every summary the daemon sends (ADR 0108: the sidebar, the Board and
//! the tray read only these): Projects, Workspaces, Sessions and
//! Harnesses, folded from the summaries subscription, with a revision that
//! changes whenever anything does, so views recompute only then (phase 7,
//! Builder B folds the feeds; the reads below are frozen).

use std::collections::BTreeMap;

use ensemblr_client::{HarnessInfo, ProjectInfo, SessionState, SessionSummary, WorkspaceSummary};
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};

/// The summaries, as the daemon last sent them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Store {
    pub(crate) revision: u64,
    pub(crate) projects: BTreeMap<ProjectId, ProjectInfo>,
    pub(crate) workspaces: BTreeMap<WorkspaceId, WorkspaceSummary>,
    pub(crate) sessions: BTreeMap<SessionId, SessionSummary>,
    pub(crate) harnesses: Vec<HarnessInfo>,
}

impl Store {
    /// Changes whenever anything in the store does.
    pub(crate) const fn revision(&self) -> u64 {
        self.revision
    }

    /// Every Project, by id.
    pub(crate) fn projects(&self) -> impl Iterator<Item = &ProjectInfo> {
        self.projects.values()
    }

    /// A Project.
    pub(crate) fn project(&self, project: ProjectId) -> Option<&ProjectInfo> {
        self.projects.get(&project)
    }

    /// Every Workspace, live and archived, by id: by creation, since ids
    /// are UUID v7.
    pub(crate) fn workspaces(&self) -> impl Iterator<Item = &WorkspaceSummary> {
        self.workspaces.values()
    }

    /// A Workspace.
    pub(crate) fn workspace(&self, workspace: WorkspaceId) -> Option<&WorkspaceSummary> {
        self.workspaces.get(&workspace)
    }

    /// `workspace`'s Sessions, by id.
    pub(crate) fn sessions_of(
        &self,
        workspace: WorkspaceId,
    ) -> impl Iterator<Item = &SessionSummary> {
        self.sessions
            .values()
            .filter(move |session| session.workspace == workspace)
    }

    /// Every Harness, as the daemon last probed it.
    pub(crate) fn harnesses(&self) -> &[HarnessInfo] {
        &self.harnesses
    }

    /// How many Sessions run a turn or wait for the user: what "Stop all
    /// agents and quit" would stop.
    pub(crate) fn running_sessions(&self) -> u32 {
        let running = self.sessions.values().filter(|session| {
            matches!(
                session.state,
                SessionState::Starting
                    | SessionState::Running
                    | SessionState::AwaitingApproval
                    | SessionState::AwaitingAnswer
            )
        });
        u32::try_from(running.count()).unwrap_or(u32::MAX)
    }
}
