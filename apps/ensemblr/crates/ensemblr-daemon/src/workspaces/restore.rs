//! Restoring a Workspace (the guide's "The worktree folder is reclaimed"):
//! clear the destination of residue, check the branch out where it was,
//! put the snapshot back unstaged, copy back `.context/` and the kept
//! files, and clear the setup mark so that setup runs again. A live
//! Workspace whose worktree went missing comes back from its branch.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::branch::Placement;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::{Failure, MoveState, Notice, Response, WorkState};

use super::archive::{blocking_failed, current};
use super::{base, copy_files, create, setup};
use crate::files;
use crate::git::cli;
use crate::shared::Shared;
use crate::state::WorkspaceEntry;
use crate::store::{self, ArchiveRow, StoreError};
use crate::workspaces;

/// `RestoreWorkspace`: an archived Workspace, or a live one whose worktree
/// went missing, which comes back from its branch. Brings `workspace` back in
/// `shared` and answers with it and any notices.
///
/// A missing Workspace may be one whose archive was cut off after its worktree
/// went, so what that archive kept comes back with it. Restoring a copy a Move
/// left behind takes the Workspace back: the Move is Reclaimed in the same
/// transaction, so a later `finish_pending` discards the target's staged
/// arrival instead of making a second live copy (ADR 0194).
///
/// # Errors
///
/// Fails when the Workspace is unknown, busy or can't be put back.
pub(crate) async fn restore(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (entry, root, project_slug) = current(shared, workspace)?;
    let archived = entry.workspace.lifecycle == Lifecycle::Archived;
    if !archived && entry.work != WorkState::Missing {
        return Err(Failure::NotArchived);
    }
    let left = if archived {
        None
    } else {
        super::archive::left_behind(shared, &entry, &root, &project_slug)?
    };
    workspaces::set_work(shared, workspace, WorkState::Restoring);
    let archive = entry
        .archive
        .as_ref()
        .filter(|_| archived)
        .or(left.as_ref());
    let restored = put_back(shared, &entry, &root, archive).await;
    let notices = match restored {
        Ok(notices) => notices,
        Err(failure) => {
            workspaces::set_work(shared, workspace, entry.work);
            return Err(failure);
        }
    };
    if archived {
        let moved = entry.workspace.moved_to.as_ref().map(|moved| moved.mv);
        let recorded = workspaces::record(shared, workspace, &WorkspaceEvent::Restored, |sql| {
            moved.map_or(Ok(()), |mv| {
                crate::moves::ledger::out_set(sql, mv, MoveState::Reclaimed)
                    .map_err(|failure| StoreError::Encode(failure.to_string()))
            })
        });
        if let Err(failure) = recorded {
            workspaces::set_work(shared, workspace, entry.work);
            return Err(failure);
        }
    }
    workspaces::set_work(shared, workspace, WorkState::Ready);
    workspaces::reread_settings(shared, workspace);
    super::names::branch_moved(shared, workspace);
    setup::start(shared, workspace);
    workspaces::answer(shared, workspace, notices)
}

/// Checks the branch out where it was, then puts what `archive` kept back,
/// and clears the setup mark.
async fn put_back(
    shared: &Shared,
    entry: &WorkspaceEntry,
    root: &Path,
    archive: Option<&ArchiveRow>,
) -> Result<Vec<Notice>, Failure> {
    let path = &entry.place.path;
    if path.exists() {
        if workspaces::sweepable(shared, path) {
            workspaces::sweep(shared, path);
        } else if archive.is_none() || !remove_leftover(shared, entry, root).await {
            return Err(Failure::DestinationExists { path: path.clone() });
        }
    }
    check_out(shared, entry, root, archive).await?;
    let finished = finish(shared, entry, root, archive).await;
    if finished.is_err() {
        // Only what this restore added goes; the snapshot ref and the kept
        // `.context/` stay, so the next restore starts from the same state.
        roll_back(shared, entry, root).await;
    }
    finished
}

/// Everything after the checkout: the snapshot, `.context/` and the mark.
async fn finish(
    shared: &Shared,
    entry: &WorkspaceEntry,
    root: &Path,
    archive: Option<&ArchiveRow>,
) -> Result<Vec<Notice>, Failure> {
    let path = &entry.place.path;
    if let Err(error) = create::write_context_ignore(path) {
        tracing::warn!(%error, "couldn't keep .context/ out of git");
    }
    let mut notices = Vec::new();
    if let Some(archive) = archive {
        notices.extend(apply_snapshot(shared, entry, root, archive).await?);
        copy_back(path, archive).await?;
    }
    let workspace = entry.workspace.id;
    shared
        .state
        .store()
        .local(|sql| store::put_mark(sql, workspace, None))
        .map_err(|error| workspaces::internal(&error))?;
    workspaces::change(shared, workspace, |stored| stored.mark = None);
    Ok(notices)
}

/// Removes the worktree an earlier restore of this Workspace added and never
/// finished (it failed, or the daemon stopped): registered at its own path on
/// its own branch. Nothing is lost: the snapshot ref and the kept
/// `.context/` are untouched and the next steps put them back. Whether it
/// was one.
async fn remove_leftover(shared: &Shared, entry: &WorkspaceEntry, root: &Path) -> bool {
    let config = &shared.config;
    let path = &entry.place.path;
    let git_lock = shared.state.project_lock(entry.workspace.project);
    let _held = git_lock.lock().await;
    let Ok(worktrees) = cli::worktree_list(config, root).await else {
        return false;
    };
    let here = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
    let ours = worktrees.iter().any(|worktree| {
        worktree.path == here && worktree.branch.as_deref() == Some(entry.workspace.branch.as_str())
    });
    if !ours {
        return false;
    }
    if let Err(failure) = cli::worktree_remove(config, root, path).await {
        tracing::warn!(%failure, "couldn't remove a restore's leftover worktree");
        return false;
    }
    workspaces::sweep(shared, path);
    !path.exists()
}

/// Undoes this restore's `git worktree add` after a later step failed.
async fn roll_back(shared: &Shared, entry: &WorkspaceEntry, root: &Path) {
    let config = &shared.config;
    let path = &entry.place.path;
    let git_lock = shared.state.project_lock(entry.workspace.project);
    let _held = git_lock.lock().await;
    if let Err(failure) = cli::worktree_remove(config, root, path).await {
        tracing::warn!(%failure, "couldn't remove the worktree a failed restore added");
    }
    workspaces::sweep(shared, path);
    let _pruned = cli::worktree_prune(config, root).await;
}

/// `git worktree add` of the Workspace's branch at its path, under the
/// Project's git lock, unless another worktree holds the branch. A branch
/// the archive deleted comes back from its snapshot's parent.
async fn check_out(
    shared: &Shared,
    entry: &WorkspaceEntry,
    root: &Path,
    archive: Option<&ArchiveRow>,
) -> Result<(), Failure> {
    let config = &shared.config;
    let (path, branch) = (&entry.place.path, &entry.workspace.branch);
    let git_lock = shared.state.project_lock(entry.workspace.project);
    let _held = git_lock.lock().await;
    if let Err(failure) = cli::worktree_prune(config, root).await {
        tracing::warn!(%failure, "couldn't prune worktrees");
    }
    let head = format!("refs/heads/{branch}");
    if !base::exists(root, &head)? {
        let snapshot = archive.and_then(|archive| archive.snapshot_ref.as_deref());
        let tip = match snapshot {
            Some(snapshot) => cli::rev_parse(config, root, &format!("{snapshot}^")).await?,
            None => None,
        };
        let Some(tip) = tip else {
            return Err(Failure::BranchNotFound {
                branch: branch.clone(),
            });
        };
        // An empty old value: create it, never move one made meanwhile.
        cli::update_ref(config, root, &head, &tip, Some("")).await?;
    }
    let worktrees = cli::worktree_list(config, root).await?;
    create::refuse_held(shared, branch, &worktrees, root)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            tracing::warn!(%error, "couldn't make the worktree's folder");
            Failure::Internal
        })?;
    }
    cli::worktree_add(config, root, path, branch, &Placement::Checkout).await
}

/// Puts the snapshot's work into the worktree, unstaged, if the branch
/// still ends where the snapshot started; otherwise moves it to an
/// `unapplied` ref of its own, which a later archive can't overwrite, with
/// a notice.
async fn apply_snapshot(
    shared: &Shared,
    entry: &WorkspaceEntry,
    root: &Path,
    archive: &ArchiveRow,
) -> Result<Option<Notice>, Failure> {
    let config = &shared.config;
    let Some(snapshot) = archive.snapshot_ref.as_deref() else {
        return Ok(None);
    };
    let parent = cli::rev_parse(config, root, &format!("{snapshot}^")).await?;
    let tip = cli::rev_parse(
        config,
        root,
        &format!("refs/heads/{}", entry.workspace.branch),
    )
    .await?;
    if parent.is_none() || parent != tip {
        set_aside(shared, entry.workspace.id, root, snapshot).await?;
        return Ok(Some(Notice::ArchivedChangesNotApplied));
    }
    cli::restore_snapshot(config, &entry.place.path, snapshot).await?;
    Ok(None)
}

/// Moves the snapshot at `snapshot` to
/// `refs/ensemblr/unapplied/<id>-<timestamp>`, where it stays until the
/// Workspace is deleted.
async fn set_aside(
    shared: &Shared,
    workspace: WorkspaceId,
    root: &Path,
    snapshot: &str,
) -> Result<(), Failure> {
    let config = &shared.config;
    let Some(commit) = cli::rev_parse(config, root, snapshot).await? else {
        return Ok(());
    };
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ");
    let aside = format!("{}{stamp}", super::archive::unapplied_prefix(workspace));
    cli::update_ref(config, root, &aside, &commit, Some("")).await?;
    cli::delete_ref(config, root, snapshot).await?;
    tracing::info!(%aside, "kept the archived changes that couldn't be applied");
    Ok(())
}

/// Copies `.context/` and the kept files back into the worktree at
/// `path`, never through a link the branch committed. Anything it can't
/// copy fails the restore, which rolls back: the archive's folder is then
/// still the only copy, and the next archive would delete it.
async fn copy_back(path: &Path, archive: &ArchiveRow) -> Result<(), Failure> {
    let (directory, files_dir, path) = (
        archive.directory.clone(),
        archive.files_dir.clone(),
        path.to_owned(),
    );
    let copied = tokio::task::spawn_blocking(move || {
        files::copy_tree(&directory.join(".context"), &path, Path::new(".context"))?;
        files_dir.map_or(Ok(()), |files_dir| put_kept(&files_dir, &path, |_| true))
    })
    .await
    .map_err(|error| blocking_failed(&error))?;
    copied.map_err(|error| {
        tracing::warn!(%error, "couldn't put everything the archive kept back");
        Failure::Internal
    })
}

/// Copies the files an archive kept in `files_dir` that `wanted` takes back
/// into the worktree at `path`, as [`copy_files::copy_back_all`] places them.
///
/// # Errors
///
/// `files_dir` can't be listed, or a file of it found no place.
fn put_kept(files_dir: &Path, path: &Path, wanted: fn(&Path) -> bool) -> std::io::Result<()> {
    let mut kept = files::files_under(files_dir)?;
    kept.retain(|file| wanted(file));
    if copy_files::copy_back_all(files_dir, path, &kept) {
        Ok(())
    } else {
        Err(std::io::Error::other("a kept file wasn't copied back"))
    }
}

/// Puts the files an earlier copy of a Workspace kept in `files_dir` into the
/// worktree at `path`, where a Move has just brought it back. Nothing under
/// `.context/`: that travels with the Move. Repeating it changes nothing.
///
/// # Errors
///
/// `Internal` when a kept file can't be placed; `files_dir` stays as it was.
pub(crate) async fn put_back_kept(path: &Path, files_dir: &Path) -> Result<(), Failure> {
    let (path, files_dir) = (path.to_owned(), files_dir.to_owned());
    tokio::task::spawn_blocking(move || {
        put_kept(&files_dir, &path, |file| !file.starts_with(".context"))
    })
    .await
    .map_err(|error| blocking_failed(&error))?
    .map_err(|error| {
        tracing::warn!(%error, "couldn't put the kept files back");
        Failure::Internal
    })
}
