//! Merging a Child worktree back into the root worktree (ADR 0205), under
//! the Workspace's lock and the Project's git lock:
//!
//! 1. `precheck` on facts read from git and the records;
//! 2. `git merge-tree --write-tree`, which writes objects and changes
//!    nothing else: a conflict refuses here;
//! 3. `git commit-tree` of that tree on both tips;
//! 4. `git merge --ff-only <commit>` in the root, which refuses, changing
//!    nothing, when the root's uncommitted files are in the way;
//! 5. the `Merged` record, then the child's teardown. A step after the
//!    record that fails is logged and the rest go on: the merge happened.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::bundle::GitOid;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::worktree::{
    MergeFacts, MergeRefusal, WorktreeEvent, WorktreeState, precheck, supports_merge_tree,
};
use ensemblr_core::{SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::Failure;

use super::{Located, MERGED_PATHS_KEPT, Merged, locate, teardown};
use crate::git::cli::{self, FastForward, Merging};
use crate::git::read;
use crate::shared::Shared;
use crate::workspaces;

/// What the merge made of the root.
struct Done {
    commit: GitOid,
    files_changed: u32,
    files: Vec<String>,
}

pub(super) async fn merge_back(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Result<Merged, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    shared.state.refuse_if_held(workspace)?;
    let located = locate(shared, workspace, worktree)?;
    if located.child.state != WorktreeState::Live {
        return Err(refused(MergeRefusal::NotLive));
    }
    workspaces::live_worktree(shared, workspace)?;
    let done = {
        let git_lock = shared.state.project_lock(located.project);
        let _git = git_lock.lock().await;
        merge(shared, workspace, &located).await?
    };
    let event = WorkspaceEvent::Worktree(WorktreeEvent::Merged {
        worktree,
        commit: done.commit.clone(),
    });
    workspaces::record(shared, workspace, &event, |_| Ok(())).inspect_err(|failure| {
        tracing::error!(%failure, "a Child worktree merged but its record failed; the next start records it");
    })?;
    // The note every root hears of this merge, the app's included.
    crate::sessions::child_notes::merged_files(shared, worktree, done.files.clone());
    end_child(shared, workspace, &located, &done.commit).await;
    Ok(Merged {
        commit: done.commit,
        files_changed: done.files_changed,
        files: done.files,
    })
}

/// Steps 1 to 4: checks, merges and moves the root's branch.
async fn merge(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    located: &Located,
) -> Result<Done, Failure> {
    let config = &shared.config;
    let child_head = oid_of(shared, &located.folder).await?;
    let before = oid_of(shared, &located.root).await?;
    let facts = facts(shared, workspace, located, &before, &child_head).await?;
    precheck(&facts).map_err(refused)?;
    let tree =
        match cli::merge_tree(config, &located.root, before.as_str(), child_head.as_str()).await? {
            Merging::Clean(tree) => tree,
            Merging::Conflicts(files) => return Err(refused(MergeRefusal::Conflicts { files })),
        };
    let message = format!("Merge worktree {}", located.child.name);
    let parents = [before.as_str(), child_head.as_str()];
    let commit = cli::commit_tree(config, &located.root, &tree, &parents, &message).await?;
    match cli::fast_forward(config, &located.root, &commit).await? {
        FastForward::Done => {}
        FastForward::Blocked(files) => return Err(refused(MergeRefusal::RootDirty { files })),
    }
    let commit = GitOid::parse(&commit).map_err(|_| Failure::Internal)?;
    let (files_changed, files) = changed(&located.root, &before, &commit).await;
    Ok(Done {
        commit,
        files_changed,
        files,
    })
}

/// What [`precheck`] weighs, read now.
async fn facts(
    shared: &Shared,
    workspace: WorkspaceId,
    located: &Located,
    root_head: &GitOid,
    child_head: &GitOid,
) -> Result<MergeFacts, Failure> {
    let version = cli::version(&shared.config).await;
    let (folder, root_folder) = (located.folder.clone(), located.root.clone());
    let (root, child) = (root_head.clone(), child_head.clone());
    let joined =
        tokio::task::spawn_blocking(move || -> Result<(Vec<String>, u32, bool), String> {
            let detached = read::open(&root_folder)
                .and_then(|repo| read::head(&repo))
                .map_err(|error| error.to_string())?
                .1
                .is_none();
            let repo = read::open(&folder).map_err(|error| error.to_string())?;
            let dirty = read::status_paths(&repo).map_err(|error| error.to_string())?;
            let ahead = ahead(&repo, &child, &root).map_err(|error| error.to_string())?;
            Ok((dirty, ahead, detached))
        })
        .await;
    let (dirty_files, ahead_by, root_detached) = match joined {
        Ok(Ok(found)) => found,
        Ok(Err(error)) => {
            tracing::warn!(%error, "couldn't read a Child worktree's state");
            return Err(Failure::Internal);
        }
        Err(error) => {
            tracing::error!(%error, "reading a Child worktree's state panicked");
            return Err(Failure::Internal);
        }
    };
    Ok(MergeFacts {
        busy: busy_sessions(shared, workspace, located.child.id),
        child_dirty: dirty_files,
        merge_tree_supported: version.as_deref().is_some_and(supports_merge_tree),
        root_detached,
        child_ahead: ahead_by,
    })
}

/// How many commits `child` has that `root` lacks.
fn ahead(repo: &gix::Repository, child: &GitOid, root: &GitOid) -> gix::Result<u32> {
    let child = read::resolve(repo, child.as_str())?;
    let root = read::resolve(repo, root.as_str())?;
    read::ahead_behind(repo, child, root).map(|(ahead, _)| ahead)
}

/// The open Sessions of the child `worktree` in `workspace` whose live feeds in
/// `shared` report a turn under way. Returns their ids.
fn busy_sessions(shared: &Shared, workspace: WorkspaceId, worktree: WorktreeId) -> Vec<SessionId> {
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
    open.into_iter()
        .filter(|session| {
            shared
                .live
                .hub
                .session(*session)
                .is_some_and(|feed| feed.summary().state.in_turn())
        })
        .collect()
}

/// `HEAD` of the worktree at `folder`.
async fn oid_of(shared: &Shared, folder: &Path) -> Result<GitOid, Failure> {
    cli::rev_parse(&shared.config, folder, "HEAD")
        .await?
        .and_then(|head| GitOid::parse(&head).ok())
        .ok_or(Failure::Internal)
}

/// How many files differ between two commits, and the first
/// [`MERGED_PATHS_KEPT`] of them; none if they can't be read.
async fn changed(root: &Path, old: &GitOid, new: &GitOid) -> (u32, Vec<String>) {
    let (root, old, new) = (root.to_owned(), old.clone(), new.clone());
    let listed = tokio::task::spawn_blocking(move || {
        let repo = read::open(&root)?;
        let old = read::resolve(&repo, old.as_str())?;
        let new = read::resolve(&repo, new.as_str())?;
        read::changed_between(&repo, old, new)
    })
    .await;
    match listed {
        Ok(Ok(files)) => (
            u32::try_from(files.len()).unwrap_or(u32::MAX),
            files.into_iter().take(MERGED_PATHS_KEPT).collect(),
        ),
        Ok(Err(error)) => {
            tracing::warn!(%error, "couldn't list the files a merge changed");
            (0, Vec::new())
        }
        Err(error) => {
            tracing::error!(%error, "listing the files a merge changed panicked");
            (0, Vec::new())
        }
    }
}

/// Step 5 after the record: closes the child's Sessions, stops its
/// terminals, removes its folder, and deletes its branch once the root's
/// branch holds its tip.
async fn end_child(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    located: &Located,
    merged: &GitOid,
) {
    teardown::close_sessions(shared, workspace, located.child.id).await;
    teardown::stop_terminals(shared, workspace, located.child.id).await;
    if !teardown::preserve(shared, located).await {
        super::refresh(shared, workspace).await;
        return;
    }
    let proven = holds_tip(shared, located, merged).await;
    teardown::remove(shared, located.gone(), proven.as_deref()).await;
    super::refresh(shared, workspace).await;
}

/// The tip of the branch of `located`, if `merged` holds it, so deleting the
/// branch at that tip loses no commit. `shared` names the `git` to run.
async fn holds_tip(shared: &Shared, located: &Located, merged: &GitOid) -> Option<String> {
    let branch = format!("refs/heads/{}", located.child.branch);
    let tip = match cli::rev_parse(&shared.config, &located.root, &branch).await {
        Ok(Some(tip)) => tip,
        Ok(None) => return None,
        Err(failure) => {
            tracing::warn!(%failure, "couldn't read a Child worktree's branch");
            return None;
        }
    };
    let (root, merged, at) = (located.root.clone(), merged.clone(), tip.clone());
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&root).ok()?;
        let tip = read::resolve(&repo, &at).ok()?;
        let merged = read::resolve(&repo, merged.as_str()).ok()?;
        read::merge_base(&repo, tip, merged)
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

const fn refused(refusal: MergeRefusal) -> Failure {
    Failure::MergeRefused { refusal }
}
