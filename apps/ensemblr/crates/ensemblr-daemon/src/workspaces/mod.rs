//! Workspaces: create, adopt or refuse, copy files, run setup, name,
//! rename, move on the Board, archive, restore and delete (phase 4,
//! Builder C). What `live` asks of the lifecycle is here too.
#![expect(dead_code, reason = "step 0: live calls these")]

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::Failure;

use crate::git::WorkspaceGit;
use crate::shared::Shared;

/// Where `workspace`'s git is, for the watcher and the change stats.
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`], or [`Failure::AlreadyArchived`] for one
/// with no worktree.
pub(crate) fn git(shared: &Shared, workspace: WorkspaceId) -> Result<WorkspaceGit, Failure> {
    let _ = shared;
    Err(Failure::UnknownWorkspace { workspace })
}

/// `workspace` got its first detail subscriber: run its setup script unless
/// its fingerprint is unchanged.
pub(crate) fn opened(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let _ = (shared, workspace);
}

/// `workspace`'s `.ensemblr/settings.toml` may have changed: read it again
/// and put the Workspace's new detail to the hub.
pub(crate) fn settings_changed(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let _ = (shared, workspace);
}
