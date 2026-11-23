//! What ends a child, after a merge back or a discard: its Sessions close,
//! its terminals stop, its folder goes and so does its branch. Every step
//! is best effort and logged: by the time these run the child's end is
//! recorded, so a failure here leaves residue, never a wrong record.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::{SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::Request;

use ensemblr_core::{BranchName, ProjectId};

use crate::git::cli;
use crate::shared::Shared;
use crate::{sessions, workspaces};

/// Closes, stopping its Harness first, every open Session whose worktree is
/// `worktree`.
pub(super) async fn close_sessions(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) {
    let open: Vec<SessionId> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| {
            entry
                .workspace
                .sessions
                .iter()
                .filter(|(_, session)| !session.closed && session.worktree == Some(worktree))
                .map(|(id, _)| *id)
                .collect()
        })
        .unwrap_or_default();
    for session in open {
        if let Err(failure) = sessions::handle(shared, Request::CloseSession { session }).await {
            tracing::warn!(%failure, %session, "couldn't close a Session of an ended Child worktree");
        }
    }
}

/// Stops the terminals started in `worktree`.
///
/// A seam: the terminal registry keeps a Workspace per terminal, not a
/// worktree, so nothing here can tell a child's terminals from the
/// root's yet. Phase 21's terminal part fills it in; until it does, a shell
/// left in a removed folder ends with its own `cd` failing.
#[expect(
    clippy::unused_async,
    reason = "the terminal part awaits the terminals' end here"
)]
pub(super) async fn stop_terminals(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _worktree: WorktreeId,
) {
}

/// What goes when a child does: its folder, in `root`'s repository, and its
/// branch.
#[derive(Debug, Clone, Copy)]
pub(super) struct Gone<'a> {
    pub(super) project: ProjectId,
    /// The root worktree, which git runs in.
    pub(super) root: &'a Path,
    pub(super) folder: &'a Path,
    pub(super) branch: &'a BranchName,
}

/// Removes the child's folder and, if `delete_branch`, its branch. Holds
/// the Project's git lock while git writes.
pub(super) async fn remove(shared: &Shared, gone: Gone<'_>, delete_branch: bool) {
    let config = &shared.config;
    let git_lock = shared.state.project_lock(gone.project);
    let _held = git_lock.lock().await;
    if workspaces::is_worktree(gone.folder)
        && let Err(failure) = cli::worktree_remove(config, gone.root, gone.folder).await
    {
        tracing::warn!(%failure, folder = %gone.folder.display(), "couldn't remove a Child worktree");
    }
    sweep(shared, gone.folder);
    if let Err(failure) = cli::worktree_prune(config, gone.root).await {
        tracing::warn!(%failure, "couldn't prune worktrees");
    }
    let branch = gone.branch;
    if delete_branch
        && workspaces::base::exists(gone.root, &format!("refs/heads/{branch}"))
            .unwrap_or(false)
        && let Err(failure) = cli::branch_delete(config, gone.root, branch).await
    {
        tracing::warn!(%failure, %branch, "couldn't delete a Child worktree's branch");
    }
}

/// Clears what is left at `folder` once git removed the worktree: a build or
/// a log that outlived it. Only under the root's `worktrees/`, and only
/// where no checkout remains. Then its Workspace's folder, if that is empty.
fn sweep(shared: &Shared, folder: &Path) {
    let worktrees = crate::root::places(shared).worktrees();
    if folder.starts_with(&worktrees)
        && folder != worktrees
        && folder.exists()
        && !folder.join(".git").exists()
        && let Err(error) = std::fs::remove_dir_all(folder)
    {
        tracing::warn!(%error, folder = %folder.display(), "couldn't clear a Child worktree's residue");
    }
    // Fails while a sibling lives there, which is the point.
    for parent in folder.ancestors().skip(1).take(2) {
        if parent.starts_with(&worktrees) && parent != worktrees {
            let _empty = std::fs::remove_dir(parent);
        }
    }
}
