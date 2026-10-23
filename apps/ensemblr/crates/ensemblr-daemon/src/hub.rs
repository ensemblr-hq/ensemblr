//! The hub: every subscriber, and the latest summary and detail of every
//! Workspace (ADR 0108). The lifecycle and the change stats put facts in;
//! the hub merges them and pushes each subscriber at most one update per
//! Workspace per frame, keeping the latest when a client's queue is full
//! (phase 4, Builder D).
#![expect(
    dead_code,
    clippy::needless_pass_by_value,
    clippy::unused_self,
    reason = "step 0 stubs; Builder D implements them"
)]

use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{
    ChangeTotals, FileChange, ProjectInfo, WatchState, WorkspaceDetail, WorkspaceSummary,
};

/// Subscribers and what they follow.
#[derive(Debug, Default)]
pub(crate) struct Hub {}

impl Hub {
    /// No subscribers, nothing known.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The lifecycle's view of a Workspace, after any change to its record,
    /// state, setup or settings. The hub keeps the `summary.changes`,
    /// `files` and `watch` it was given by [`Hub::put_changes`] and
    /// [`Hub::put_watch`], whatever `detail` says.
    pub(crate) fn put_workspace(&self, detail: WorkspaceDetail) {
        let _ = detail;
    }

    /// A Workspace was deleted.
    pub(crate) fn remove_workspace(&self, workspace: WorkspaceId) {
        let _ = workspace;
    }

    /// A Project was added or changed.
    pub(crate) fn put_project(&self, project: ProjectInfo) {
        let _ = project;
    }

    /// A Project was removed.
    pub(crate) fn remove_project(&self, project: ProjectId) {
        let _ = project;
    }

    /// A Workspace's changes, as the change stats worked them out.
    pub(crate) fn put_changes(
        &self,
        workspace: WorkspaceId,
        totals: ChangeTotals,
        files: Vec<FileChange>,
    ) {
        let _ = (workspace, totals, files);
    }

    /// Whether a Workspace's files are watched.
    pub(crate) fn put_watch(&self, workspace: WorkspaceId, watch: WatchState) {
        let _ = (workspace, watch);
    }

    /// A Workspace's latest changes, for answers the lifecycle builds.
    pub(crate) fn changes(&self, workspace: WorkspaceId) -> Option<ChangeTotals> {
        let _ = workspace;
        None
    }

    /// Every Workspace as the hub has it, for a new summaries subscriber.
    pub(crate) fn summaries(&self) -> Vec<WorkspaceSummary> {
        Vec::new()
    }
}
