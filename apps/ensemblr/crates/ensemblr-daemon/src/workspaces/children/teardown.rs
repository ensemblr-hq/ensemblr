//! What ends a child, after a merge back or a discard: its Sessions close,
//! its terminals stop, its folder goes and so does its branch. Every step
//! is best effort and logged: by the time these run the child's end is
//! recorded, so a failure here leaves residue, never a wrong record.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::{SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::Request;

use ensemblr_core::{BranchName, ProjectId};

use super::{Located, discard};
use crate::git::{cli, read};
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

/// Stops the terminals started in `worktree`, and closes their tabs.
pub(super) async fn stop_terminals(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) {
    crate::terminals::stop_in_worktree(shared, workspace, worktree).await;
}

/// Keeps what a child that ends may hold, before its folder goes: its
/// `.context/` moves to the root's `.context/worktrees/<slug>/`, and uncommitted
/// or untracked files, or commits a detached HEAD holds, are committed under
/// `refs/ensemblr/worktrees/<id>`. Answers `false` when either failed: the
/// caller then leaves the folder and branch in place.
pub(super) async fn preserve(shared: &Shared, located: &Located) -> bool {
    if !move_context(located).await {
        return false;
    }
    if !workspaces::is_worktree(&located.folder) {
        return true;
    }
    let (folder, branch) = (
        located.folder.clone(),
        format!("refs/heads/{}", located.child.branch),
    );
    let unsaved = tokio::task::spawn_blocking(move || {
        let Ok(repo) = read::open(&folder) else {
            return true;
        };
        let dirty = read::status_paths(&repo).map_or(true, |paths| !paths.is_empty());
        // Commits on a detached HEAD are on no branch.
        let off_branch = read::head(&repo)
            .is_ok_and(|(head, _)| read::resolve(&repo, &branch).map_or(true, |tip| tip != head));
        dirty || off_branch
    })
    .await
    .unwrap_or(true);
    if !unsaved {
        return true;
    }
    match discard::keep(shared, located).await {
        Ok(name) => {
            tracing::info!(%name, "kept the files of an ended Child worktree");
            true
        }
        Err(failure) => {
            tracing::warn!(%failure, folder = %located.folder.display(), "couldn't keep a Child worktree's files; its folder stays");
            false
        }
    }
}

/// [`move_context_now`] off the async runtime's threads; `false`, logged,
/// when it failed.
pub(super) async fn move_context(located: &Located) -> bool {
    let located = located.clone();
    match tokio::task::spawn_blocking(move || move_context_now(&located)).await {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            tracing::warn!(%error, "couldn't move a Child worktree's .context/");
            false
        }
        Err(error) => {
            tracing::error!(%error, "moving a Child worktree's .context/ panicked");
            false
        }
    }
}

/// Moves the child's `.context/` (a real directory) under the root's,
/// never through a link of the root's.
fn move_context_now(located: &Located) -> std::io::Result<()> {
    let from = located.folder.join(".context");
    if !std::fs::symlink_metadata(&from).is_ok_and(|meta| meta.is_dir()) {
        return Ok(());
    }
    let context = located.root.join(".context");
    if std::fs::symlink_metadata(&context).is_err()
        && let Err(error) = super::super::create::write_context_ignore(&located.root)
    {
        tracing::warn!(%error, "couldn't keep .context/ out of git");
    }
    let parent =
        crate::context_files::dir_inside(&located.root, Path::new(".context/worktrees"), 0o755)?;
    let mut to = parent.join(&located.child.slug);
    if to.symlink_metadata().is_ok() {
        to = parent.join(format!("{}-{}", located.child.slug, located.child.id));
    }
    std::fs::rename(&from, &to).or_else(|_| {
        let copied = copy_dir(&from, &to);
        if copied.is_err() {
            let _partial = std::fs::remove_dir_all(&to);
        }
        copied?;
        std::fs::remove_dir_all(&from)
    })
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(entry.path())?, &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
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
        && workspaces::base::exists(gone.root, &format!("refs/heads/{branch}")).unwrap_or(false)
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
