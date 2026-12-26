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
pub(super) fn snapshot_ref(worktree: WorktreeId) -> String {
    format!("{REF_ROOT}worktrees/{worktree}")
}

/// `workspace`'s operation lock, unless another operation or a held
/// Workspace refuses it.
fn lock_unheld(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<tokio::sync::OwnedMutexGuard<()>, Failure> {
    let held = shared.state.workspace_lock(workspace)?;
    shared.state.refuse_if_held(workspace)?;
    Ok(held)
}

pub(super) async fn discard(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<String, Failure> {
    let _held = lock_unheld(shared, workspace)?;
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
        .map(|entry| {
            entry
                .workspace
                .live_children()
                .map(|child| child.id)
                .collect()
        })
        .unwrap_or_default();
    for worktree in live {
        discard_locked(shared, workspace, worktree).await?;
    }
    Ok(())
}

/// [`discard`] for `worktree` of `workspace`, under the operation lock its
/// caller holds: snapshots the child, records it discarded and removes it from
/// disk. The snapshot's ref name.
///
/// # Errors
///
/// An unknown or ended child, a failed capture, or a store failure.
async fn discard_locked(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<String, Failure> {
    let located = locate(shared, workspace, worktree)?;
    if located.child.state != WorktreeState::Live {
        return Err(Failure::WorktreeNotFound);
    }
    teardown::close_sessions(shared, workspace, worktree).await;
    teardown::stop_terminals(shared, workspace, worktree).await;
    let name = keep(shared, &located).await?;
    if !teardown::move_context(shared, &located).await {
        return Err(Failure::CaptureFailed {
            what: Capture::Snapshot,
        });
    }
    let event = WorkspaceEvent::Worktree(WorktreeEvent::Discarded { worktree });
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    let proven = tip_in_snapshot(shared, &located, &name).await;
    let branch = format!("refs/heads/{}", located.child.branch);
    if proven.is_none() && workspaces::base::exists(&located.root, &branch).unwrap_or(true) {
        tracing::warn!(branch = %located.child.branch, "the branch has commits the snapshot lacks; it stays");
    }
    teardown::remove(shared, located.gone(), proven.as_deref()).await;
    super::refresh(shared, workspace).await;
    Ok(name)
}

/// The tip of the branch of `located`, if the snapshot at `name` holds it, so
/// deleting the branch at that tip loses no commit. None for an empty `name`
/// (nothing was kept), a branch that is gone, and one git can't read.
pub(super) async fn tip_in_snapshot(
    shared: &Shared,
    located: &Located,
    name: &str,
) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let config = &shared.config;
    let branch = format!("refs/heads/{}", located.child.branch);
    let tip = cli::rev_parse(config, &located.root, &branch)
        .await
        .ok()??;
    let snapshot = cli::rev_parse(config, &located.root, name)
        .await
        .ok()??;
    let (root, at) = (located.root.clone(), tip.clone());
    tokio::task::spawn_blocking(move || {
        let repo = crate::git::read::open(&root).ok()?;
        let tip = crate::git::read::resolve(&repo, &at).ok()?;
        let snapshot = crate::git::read::resolve(&repo, &snapshot).ok()?;
        crate::git::read::merge_base(&repo, tip, snapshot)
            .ok()
            .flatten()
            .map(|base| base == tip)
    })
    .await
    .ok()
    .flatten()
    .unwrap_or(false)
    .then_some(tip)
}

/// Commits the child's work and pins it at its ref; the ref's name, empty
/// when the child has neither a folder nor a branch left to keep.
pub(super) async fn keep(shared: &Shared, located: &Located) -> Result<String, Failure> {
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
    // The discard's own snapshot is never replaced: a later keep (a restart's
    // recovery) writes beside it.
    let mut name = snapshot_ref(located.child.id);
    let mut n = 0_u32;
    while cli::rev_parse(config, &located.root, &name)
        .await?
        .is_some()
    {
        n += 1;
        name = format!("{}-{n}", snapshot_ref(located.child.id));
    }
    cli::update_ref(config, &located.root, &name, &commit, None)
        .await
        .map_err(|_| failed())?;
    Ok(name)
}
