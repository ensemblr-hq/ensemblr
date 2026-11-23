//! Discarding a Child worktree (ADR 0205): its tip and its uncommitted and
//! untracked files are committed, as an archive's are, and kept under
//! `refs/ensemblr/worktrees/<id>`; then the `Discarded` record, and the
//! same teardown a merge back ends with.

use std::sync::Arc;

use ensemblr_core::bundle::REF_ROOT;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::worktree::{WorktreeEvent, WorktreeState};
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_protocol::{Capture, Failure};

use super::{Located, locate, teardown};
use crate::git::cli;
use crate::shared::Shared;
use crate::workspaces;

/// The ref a discarded child's work stays under.
fn snapshot_ref(worktree: WorktreeId) -> String {
    format!("{REF_ROOT}worktrees/{worktree}")
}

pub(super) async fn discard(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<String, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    shared.state.refuse_if_held(workspace)?;
    discard_locked(shared, workspace, worktree).await
}

/// Discards every live child of `workspace`, which the caller holds the lock
/// of: archiving one comes first. One that can't keep its work stops it, and
/// the Workspace is left as it was.
///
/// # Errors
///
/// What [`discard`] fails with for the first child that fails.
pub(crate) async fn discard_all(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<(), Failure> {
    let live: Vec<WorktreeId> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.live_children().map(|child| child.id).collect())
        .unwrap_or_default();
    for worktree in live {
        discard_locked(shared, workspace, worktree).await?;
    }
    Ok(())
}

async fn discard_locked(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<String, Failure> {
    let located = locate(shared, workspace, worktree)?;
    if located.child.state != WorktreeState::Live {
        return Err(Failure::WorktreeNotFound);
    }
    let name = keep(shared, &located).await?;
    let event = WorkspaceEvent::Worktree(WorktreeEvent::Discarded { worktree });
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    teardown::close_sessions(shared, workspace, worktree).await;
    teardown::stop_terminals(shared, workspace, worktree).await;
    teardown::remove(shared, located.gone(), true).await;
    super::refresh(shared, workspace).await;
    workspaces::publish(shared, workspace);
    Ok(name)
}

/// Commits the child's work and pins it at its ref; the ref's name, empty
/// when the child has neither a folder nor a branch left to keep.
async fn keep(shared: &Shared, located: &Located) -> Result<String, Failure> {
    let failed = || Failure::CaptureFailed {
        what: Capture::Snapshot,
    };
    let config = &shared.config;
    let commit = if workspaces::is_worktree(&located.folder) {
        let (git_dir, _) = workspaces::git_dirs(&located.folder).ok_or_else(failed)?;
        let index = config
            .places
            .data_dir
            .join("tmp")
            .join(format!("worktree-{}.index", located.child.id));
        let message = format!("ensemblr discard {}", located.child.id);
        let commit = cli::snapshot(config, &located.folder, &git_dir, &index, &message).await;
        let _gone = std::fs::remove_file(&index);
        commit.map_err(|_| failed())?
    } else {
        let branch = format!("refs/heads/{}", located.child.branch);
        match cli::rev_parse(config, &located.root, &branch).await? {
            Some(tip) => tip,
            None => return Ok(String::new()),
        }
    };
    let name = snapshot_ref(located.child.id);
    cli::update_ref(config, &located.root, &name, &commit, None)
        .await
        .map_err(|_| failed())?;
    Ok(name)
}
