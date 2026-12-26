//! At start: finishes what a crash left half done (ADR 0205).
//!
//! - A live child whose branch has commits the root's branch already holds
//!   merged back, and the daemon stopped before it recorded the `Merged`
//!   event: it is recorded, then removed.
//! - A child that ended, but whose folder or branch is still there because
//!   the daemon stopped in the teardown: the teardown runs again.
//!
//! A child with no commit of its own isn't "merged" just because its tip
//! is in the root's history: that is every new child.

use std::sync::Arc;

use ensemblr_core::bundle::GitOid;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::worktree::{WorktreeEvent, WorktreeState};
use ensemblr_core::{WorkspaceId, WorktreeId};

use super::{Located, discard, locate, teardown};
use crate::git::{cli, read};
use crate::shared::Shared;
use crate::workspaces;

/// Runs once the daemon's state is open, in the background. Expects
/// [`trust_links`] to have run first.
pub(crate) fn recover(shared: &Arc<Shared>) {
    let with_children: Vec<WorkspaceId> = shared
        .state
        .records()
        .workspaces
        .iter()
        .filter(|(_, entry)| !entry.workspace.children.is_empty())
        .map(|(id, _)| *id)
        .collect();
    if with_children.is_empty() {
        return;
    }
    let owned = Arc::clone(shared);
    let task = tokio::spawn(async move {
        for workspace in with_children {
            recover_workspace(&owned, workspace).await;
            super::refresh(&owned, workspace).await;
        }
    });
    shared.state.keep_task(task.abort_handle());
}

/// Remembers the `.context` link of every live child. `ops::started` calls
/// it before the Plans, Sessions and terminals that write in a child start.
///
/// # Arguments
///
/// * `shared` - The daemon's shared state, already open.
pub(crate) fn trust_links(shared: &Shared) {
    let live: Vec<(WorkspaceId, WorktreeId)> = shared
        .state
        .records()
        .workspaces
        .iter()
        .flat_map(|(id, entry)| {
            entry
                .workspace
                .children
                .values()
                .filter(|child| child.state == WorktreeState::Live)
                .map(|child| (*id, child.id))
                .collect::<Vec<_>>()
        })
        .collect();
    for (workspace, worktree) in live {
        if let Ok(located) = locate(shared, workspace, worktree) {
            super::context_link::trust(&located.root, &located.folder);
        }
    }
}

/// Settles each Child worktree of `workspace` that a stop left part way: a live
/// one the root holds is recorded merged, and an ended one whose folder or
/// branch is left has its teardown run again. `shared` is the daemon's state.
async fn recover_workspace(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let Ok(_held) = shared.state.workspace_lock(workspace) else {
        tracing::warn!(%workspace, "a Workspace's Child worktrees weren't checked at start: it is busy");
        return;
    };
    let children: Vec<(WorktreeId, bool)> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| {
            entry
                .workspace
                .children
                .values()
                .map(|child| (child.id, child.state == WorktreeState::Live))
                .collect()
        })
        .unwrap_or_default();
    for (worktree, live) in children {
        let Ok(located) = locate(shared, workspace, worktree) else {
            continue;
        };
        if live {
            recover_live(shared, workspace, &located).await;
        } else if located.folder.exists() || branch_left(&located) {
            if matches!(located.child.state, WorktreeState::Merged { .. }) {
                let proven = holds_tip(shared, &located).await.map(|(_, tip)| tip);
                if located.folder.exists() || proven.is_some() {
                    finish(shared, workspace, &located, proven.as_deref()).await;
                }
            } else {
                finish_discarded(shared, workspace, &located).await;
            }
        }
    }
}

/// A discarded child's leftovers. Its work is kept first, and its branch
/// goes only when the snapshot ref that now holds the work holds its tip: the
/// branch may have stayed on purpose.
async fn finish_discarded(shared: &Arc<Shared>, workspace: WorkspaceId, located: &Located) {
    let present = located.folder.exists();
    if present {
        teardown::close_sessions(shared, workspace, located.child.id).await;
        crate::terminals::stop_in_worktree(shared, workspace, located.child.id).await;
        if !teardown::preserve(shared, located).await {
            return;
        }
    }
    let name = discard::snapshot_ref(located.child.id);
    let proven = discard::tip_in_snapshot(shared, located, &name).await;
    if present || proven.is_some() {
        teardown::remove(shared, located.gone(), proven.as_deref()).await;
    }
}

/// Whether the child's branch is still in the root's repository.
fn branch_left(located: &Located) -> bool {
    workspaces::base::exists(
        &located.root,
        &format!("refs/heads/{}", located.child.branch),
    )
    .unwrap_or(false)
}

/// A live child the root already holds the work of is recorded merged.
async fn recover_live(shared: &Arc<Shared>, workspace: WorkspaceId, located: &Located) {
    let Some((root_head, tip)) = holds_tip(shared, located).await else {
        return;
    };
    let event = WorkspaceEvent::Worktree(WorktreeEvent::Merged {
        worktree: located.child.id,
        commit: root_head,
    });
    if let Err(failure) = workspaces::record(shared, workspace, &event, |_| Ok(())) {
        tracing::warn!(%failure, "couldn't record a Child worktree that merged before a restart");
        return;
    }
    tracing::info!(child = %located.child.id, "recorded a Child worktree that had merged back");
    finish(shared, workspace, located, Some(&tip)).await;
}

/// Removes the child `located` in `workspace`, its branch too while its tip
/// is still `proven`: its Sessions closed, its terminals stopped, its context
/// kept. Leaves it on disk when the context can't be kept. `shared` is the
/// daemon's state.
async fn finish(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    located: &Located,
    proven: Option<&str>,
) {
    teardown::close_sessions(shared, workspace, located.child.id).await;
    crate::terminals::stop_in_worktree(shared, workspace, located.child.id).await;
    if !teardown::preserve(shared, located).await {
        return;
    }
    teardown::remove(shared, located.gone(), proven).await;
}

/// The root's HEAD and the tip of the branch of `located`, if that branch has
/// a commit of its own and the root's HEAD holds all of its commits. `shared`
/// names the `git` to run.
async fn holds_tip(shared: &Shared, located: &Located) -> Option<(GitOid, String)> {
    let branch = format!("refs/heads/{}", located.child.branch);
    let tip = cli::rev_parse(&shared.config, &located.root, &branch)
        .await
        .ok()??;
    let (root, fork, at) = (
        located.root.clone(),
        located.child.fork.clone(),
        tip.clone(),
    );
    let head = tokio::task::spawn_blocking(move || {
        let repo = read::open(&root).ok()?;
        let tip = read::resolve(&repo, &at).ok()?;
        let fork = read::resolve(&repo, fork.as_str()).ok()?;
        let head = read::head(&repo).ok()?.0;
        let contained = read::merge_base(&repo, tip, head).ok().flatten() == Some(tip);
        (tip != fork && contained)
            .then(|| GitOid::parse(&head.to_string()).ok())
            .flatten()
    })
    .await
    .ok()
    .flatten()?;
    Some((head, tip))
}
