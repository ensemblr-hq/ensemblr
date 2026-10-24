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
use ensemblr_protocol::{Failure, Notice, Response, WorkState};

use super::archive::{blocking_failed, current};
use super::{base, copy_files, create, setup};
use crate::files;
use crate::git::cli;
use crate::shared::Shared;
use crate::state::WorkspaceEntry;
use crate::store::{self, ArchiveRow};
use crate::workspaces;

/// `RestoreWorkspace`: an archived Workspace, or a live one whose worktree
/// went missing, which comes back from its branch.
pub(crate) async fn restore(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (entry, root, _) = current(shared, workspace)?;
    let archived = entry.workspace.lifecycle == Lifecycle::Archived;
    if !archived && entry.work != WorkState::Missing {
        return Err(Failure::NotArchived);
    }
    workspaces::set_work(shared, workspace, WorkState::Restoring);
    let archive = entry.archive.as_ref().filter(|_| archived);
    let restored = put_back(shared, &entry, &root, archive).await;
    let notices = match restored {
        Ok(notices) => notices,
        Err(failure) => {
            workspaces::set_work(shared, workspace, entry.work);
            return Err(failure);
        }
    };
    if archived {
        workspaces::record(shared, workspace, &WorkspaceEvent::Restored, |_| Ok(()))?;
    }
    workspaces::set_work(shared, workspace, WorkState::Ready);
    workspaces::reread_settings(shared, workspace);
    if let Ok(git) = workspaces::git(shared, workspace) {
        shared.live.worktree_changed(workspace, Some(&git));
    }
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
        if !workspaces::sweepable(shared, path) {
            return Err(Failure::DestinationExists { path: path.clone() });
        }
        workspaces::sweep(shared, path);
    }
    check_out(shared, entry, root).await?;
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
    if let Some(stored) = shared.state.records().workspaces.get_mut(&workspace) {
        stored.mark = None;
    }
    Ok(notices)
}

/// `git worktree add` of the Workspace's branch at its path, under the
/// Project's git lock, unless another worktree holds the branch.
async fn check_out(shared: &Shared, entry: &WorkspaceEntry, root: &Path) -> Result<(), Failure> {
    let config = &shared.config;
    let (path, branch) = (&entry.place.path, &entry.workspace.branch);
    let git_lock = shared.state.project_lock(entry.workspace.project);
    let _held = git_lock.lock().await;
    if let Err(failure) = cli::worktree_prune(config, root).await {
        tracing::warn!(%failure, "couldn't prune worktrees");
    }
    if !base::exists(root, &format!("refs/heads/{branch}"))? {
        return Err(Failure::BranchNotFound {
            branch: branch.clone(),
        });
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
/// still ends where the snapshot started; otherwise leaves it under its
/// ref, with a notice.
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
        return Ok(Some(Notice::ArchivedChangesNotApplied));
    }
    cli::restore_snapshot(config, &entry.place.path, snapshot).await?;
    Ok(None)
}

/// Copies `.context/` and the kept files back into the worktree at
/// `path`. Best effort: what can't be copied is logged.
async fn copy_back(path: &Path, archive: &ArchiveRow) -> Result<(), Failure> {
    let (directory, files_dir, path) = (
        archive.directory.clone(),
        archive.files_dir.clone(),
        path.to_owned(),
    );
    let copied = tokio::task::spawn_blocking(move || {
        files::copy_tree(&directory.join(".context"), &path.join(".context"))?;
        if let Some(files_dir) = files_dir {
            copy_files::copy_all(&files_dir, &path, &files::files_under(&files_dir)?);
        }
        Ok::<(), std::io::Error>(())
    })
    .await
    .map_err(|error| blocking_failed(&error))?;
    if let Err(error) = copied {
        tracing::warn!(%error, "couldn't put everything the archive kept back");
    }
    Ok(())
}
