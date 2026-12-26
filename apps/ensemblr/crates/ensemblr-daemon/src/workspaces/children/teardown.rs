//! What ends a child, after a merge back or a discard: its Sessions close,
//! its terminals stop, its folder goes and so does its branch. Every step
//! is best effort and logged: by the time these run the child's end is
//! recorded, so a failure here leaves residue, never a wrong record.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::{SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::Request;

use ensemblr_core::{BranchName, ProjectId};

use super::{Located, discard};
use crate::git::{cli, read};
use crate::shared::Shared;
use crate::{sessions, workspaces};

/// The ids of the open Sessions of `workspace`, as `shared` records them, whose
/// worktree is `worktree`.
pub(super) fn open_sessions(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Vec<SessionId> {
    shared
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
        .unwrap_or_default()
}

/// Closes, stopping its Harness first, every open Session of `workspace` whose
/// worktree is `worktree`. `shared` is the daemon's state.
pub(super) async fn close_sessions(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) {
    for session in open_sessions(shared, workspace, worktree) {
        if let Err(failure) = sessions::handle(shared, Request::CloseSession { session }).await {
            tracing::warn!(%failure, %session, "couldn't close a Session of an ended Child worktree");
        }
    }
}

/// Keeps what a child that ends may hold, before its folder goes: a
/// `.context/` of its own, one cut before ADR 0249 made it a link to the
/// root's, moves to the root's `.context/worktrees/<slug>/`, and uncommitted
/// or untracked files, or commits a detached HEAD holds, are committed under
/// `refs/ensemblr/worktrees/<id>`. Answers `false` when either failed: the
/// caller then leaves the folder and branch in place.
pub(super) async fn preserve(shared: &Shared, located: &Located) -> bool {
    if !move_context(shared, located).await {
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
pub(super) async fn move_context(shared: &Shared, located: &Located) -> bool {
    let located = located.clone();
    let archive = match super::super::create::project_place(shared, located.project) {
        Ok((_, repo_slug)) => crate::root::places(shared)
            .archived_contexts()
            .join(repo_slug),
        Err(failure) => {
            tracing::warn!(%failure, "couldn't place a Child worktree's .context/ archive");
            crate::root::places(shared).archived_contexts()
        }
    };
    match tokio::task::spawn_blocking(move || move_context_now(&located, &archive)).await {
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
fn move_context_now(located: &Located, archive: &Path) -> std::io::Result<()> {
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
    let mut created: Option<PathBuf> = None;
    let to = match crate::context_files::dir_inside(
        &located.root,
        Path::new(".context/worktrees"),
        0o755,
    ) {
        Ok(parent) => free_name(&parent, &located.child.slug, located.child.id),
        // A link in the way: the root's `.context/` isn't ours to write
        // through, so the child's goes where an archive's does, in a
        // folder of its own.
        Err(error) if error.kind() == std::io::ErrorKind::InvalidInput => {
            let workspace = located
                .root
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            std::fs::create_dir_all(archive)?;
            let base = format!("{workspace}--{}", located.child.slug);
            let kept = free_name(archive, &base, located.child.id);
            std::fs::create_dir(&kept)?;
            created = Some(kept.clone());
            tracing::warn!(to = %kept.display(), "the root's .context/ is a link: kept a Child worktree's .context/ in the archive instead");
            kept.join(".context")
        }
        Err(error) => return Err(error),
    };
    std::fs::rename(&from, &to).or_else(|_| {
        let copied = copy_dir(&from, &to);
        if copied.is_err() {
            // `to` was free before the copy: only what it made goes.
            let _partial = std::fs::remove_dir_all(created.as_ref().unwrap_or(&to));
        }
        copied?;
        std::fs::remove_dir_all(&from)
    })
}

/// A name under `parent` nothing occupies: `base`, then with `id`, then
/// with a counter.
fn free_name(parent: &Path, base: &str, id: impl std::fmt::Display) -> PathBuf {
    let taken = |path: &Path| path.symlink_metadata().is_ok();
    let mut to = parent.join(base);
    if taken(&to) {
        to = parent.join(format!("{base}-{id}"));
    }
    let mut n = 2_u32;
    while taken(&to) {
        to = parent.join(format!("{base}-{id}-{n}"));
        n += 1;
    }
    to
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
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target)?;
        } else {
            // A pipe, socket or device: copying one would block or mean nothing.
            tracing::debug!(path = %entry.path().display(), "skipped a special file in a Child worktree's .context/");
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

/// Removes the child's folder and, with `proven`, its branch, as long as the
/// branch's tip is still `proven`, the one the caller showed is held
/// elsewhere. Holds the Project's git lock while git writes. `shared` is the
/// daemon's state and `gone` what goes.
pub(super) async fn remove(shared: &Shared, gone: Gone<'_>, proven: Option<&str>) {
    let config = &shared.config;
    let git_lock = shared.state.project_lock(gone.project);
    let _held = git_lock.lock().await;
    unlink_context(gone.folder);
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
    if let Some(tip) = proven
        && workspaces::base::exists(gone.root, &format!("refs/heads/{branch}")).unwrap_or(false)
        && let Err(failure) = cli::branch_delete_at(config, gone.root, branch, tip).await
    {
        tracing::warn!(%failure, %branch, "couldn't delete a Child worktree's branch");
    }
}

/// Drops the child's `.context` link to the root's (ADR 0249) before
/// anything removes the folder, so nothing that does can reach the root's
/// `.context/` through it, and forgets the daemon's trust in it. Only the
/// link goes; a real directory there is [`move_context`]'s.
fn unlink_context(folder: &Path) {
    crate::context_files::forget_context_link(folder);
    let link = folder.join(".context");
    if std::fs::symlink_metadata(&link).is_ok_and(|meta| meta.is_symlink())
        && let Err(error) = std::fs::remove_file(&link)
    {
        tracing::warn!(%error, link = %link.display(), "couldn't unlink a Child worktree's .context");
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

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::time::Duration;

    use super::copy_dir;

    #[test]
    fn copying_a_context_skips_a_pipe_instead_of_blocking() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("report.md"), "kept\n").unwrap();
        assert!(
            Command::new("mkfifo")
                .arg(from.join("pipe"))
                .status()
                .unwrap()
                .success()
        );
        let (sender, receiver) = std::sync::mpsc::channel();
        let (source, target) = (from.clone(), to.clone());
        std::thread::spawn(move || sender.send(copy_dir(&source, &target)));

        let copied = receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("copy_dir must not block on a pipe");

        copied.unwrap();
        assert_eq!(
            std::fs::read_to_string(to.join("report.md")).unwrap(),
            "kept\n"
        );
        assert!(!to.join("pipe").exists());
    }
}
