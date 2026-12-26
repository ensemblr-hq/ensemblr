//! `RestoreCheckpoint` (plan §1.4): refused while any of the Workspace's
//! turns runs; a backup checkpoint of how the files are now first, so the
//! restore can itself be undone; then the paths added since are removed
//! (and the folders they leave empty), and the rest written back from the
//! checkpoint with `git restore --worktree`. An ignored file the checkpoint
//! would be written over goes into the backup too, and a repository nested
//! in the worktree stays as it is: a backup can't hold its history. The
//! index and `HEAD` stay, so everything shows as unstaged changes. Each open
//! Session of the
//! Workspace gets a `checkpoint_restored` notice and a note for its next
//! turn; with `branch`, the prompt's Session branches there.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::checkpoint::{TurnId, ref_name};
use ensemblr_core::timeline::{SessionNotice, TimelineSeq};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{AgentFailure, AgentResponse, Failure, Request, Response, SessionSummary};

use super::plumbing::{GitFailed, Repo};
use super::{failed, not_found, prompts, sessions_of, subject};
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// `RestoreCheckpoint` → `Agent(Restored)`. Restores `workspace` to
/// `turn` and releases the Workspace operation lock before opening any
/// requested `branch`, so the opening can take its tab-order lock first.
pub(crate) async fn restore(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    turn: TurnId,
    branch: bool,
) -> Result<Response, Failure> {
    let running = turns_running(shared, workspace);
    if running > 0 {
        return Err(Failure::Agent(AgentFailure::TurnsRunning { running }));
    }
    let held = shared.state.workspace_lock(workspace)?;
    let git = workspaces::git(shared, workspace)?;
    let repo = super::repo(shared, &git);
    let commit = repo
        .resolve(&ref_name(workspace, turn))
        .await
        .ok_or_else(|| not_found(turn))?;
    let backup = TurnId::from_uuid(uuid::Uuid::now_v7());
    let files = put_back(repo, workspace, &commit, backup)
        .await
        .map_err(|GitFailed| failed())?;
    super::prune_later(shared, workspace);
    tracing::info!(%workspace, %turn, %backup, files, "restored a checkpoint");
    tell(shared, workspace, turn).await;
    let branched = if branch {
        drop(held);
        branch_at(shared, workspace, turn).await
    } else {
        None
    };
    Ok(Response::Agent(AgentResponse::Restored {
        backup,
        files,
        branched,
    }))
}

/// How many of `workspace`'s Sessions in `shared` run a turn or wait in one.
/// Returns the count.
pub(crate) fn turns_running(shared: &Shared, workspace: WorkspaceId) -> u32 {
    let running = shared
        .live
        .hub
        .session_feeds()
        .iter()
        .map(|feed| feed.summary())
        .filter(|summary| summary.workspace == workspace && summary.state.in_turn())
        .count();
    u32::try_from(running).unwrap_or(u32::MAX)
}

/// Takes the backup `backup` of how the files of `repo` are now, under
/// `workspace`'s refs. It holds every file putting `commit` back would
/// overwrite, an ignored one too. Returns how `commit` differs from it: each
/// path with its status letter.
async fn take_backup(
    repo: &Repo<'_>,
    workspace: WorkspaceId,
    commit: &str,
    backup: TurnId,
) -> Result<Vec<(u8, Vec<u8>)>, GitFailed> {
    let mut now = repo.state_tree().await?;
    let mut changes = repo.diff(commit, &now).await?;
    let ignored = in_the_way(repo, &changes);
    if !ignored.is_empty() {
        now = repo.state_tree_with(&ignored).await?;
        changes = repo.diff(commit, &now).await?;
    }
    let saved = repo.commit(&now, &subject(workspace, backup, None)).await?;
    repo.create_ref(&ref_name(workspace, backup), &saved)
        .await?;
    Ok(changes)
}

/// What the state tree of `repo` left out though writing back a path
/// `changes` marks deleted would overwrite it: a file at the path or on the
/// way to it, or the folder now there. Nothing inside a nested repository,
/// which stays. Returns git's bytes for those paths.
fn in_the_way(repo: &Repo<'_>, changes: &[(u8, Vec<u8>)]) -> Vec<Vec<u8>> {
    changes
        .iter()
        .filter(|(status, _)| *status == b'D')
        .filter_map(|(_, path)| {
            let path = Path::new(OsStr::from_bytes(path));
            let mut at = PathBuf::new();
            for part in path.components() {
                at.push(part);
                let full = repo.worktree.join(&at);
                let meta = fs::symlink_metadata(&full).ok()?;
                if !meta.is_dir() {
                    break;
                }
                if at != path && full.join(".git").exists() {
                    return None;
                }
            }
            Some(at.into_os_string().into_vec())
        })
        .collect()
}

/// Whether `path` is a folder itself, not a link to one.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// Whether writing `path`, under `worktree`, would reach into a repository
/// nested in it: a folder of its own `.git` at the path or above it.
fn in_nested_repository(worktree: &Path, path: &Path) -> bool {
    path.ancestors()
        .take_while(|folder| *folder != worktree)
        .any(|folder| is_folder(folder) && folder.join(".git").exists())
}

/// Takes the backup `backup`, then puts the files of `repo`, `workspace`'s,
/// back as `commit` has them, leaving nested repositories alone: a folder
/// where the backup lists an added path is one made since. Returns how many
/// paths changed.
async fn put_back(
    repo: Repo<'_>,
    workspace: WorkspaceId,
    commit: &str,
    backup: TurnId,
) -> Result<u32, GitFailed> {
    let changes = take_backup(&repo, workspace, commit, backup).await?;
    let (added, rest): (Vec<_>, Vec<_>) = changes.iter().partition(|(status, _)| *status == b'A');
    let worktree = repo.worktree.to_owned();
    let (repositories, added): (Vec<PathBuf>, Vec<PathBuf>) = added
        .iter()
        .map(|(_, path)| repo.path(path))
        .partition(|path| is_folder(path));
    let added: Vec<PathBuf> = added
        .into_iter()
        .filter(|path| !in_nested_repository(&worktree, path))
        .collect();
    let rest: Vec<Vec<u8>> = rest
        .into_iter()
        .map(|(_, path)| path)
        .filter(|path| {
            let path = repo.path(path);
            !in_nested_repository(&worktree, &path)
                && !repositories.iter().any(|nested| nested.starts_with(&path))
        })
        .cloned()
        .collect();
    let files = added.len() + rest.len();
    tokio::task::spawn_blocking(move || remove_added(&worktree, &added))
        .await
        .map_err(|_| GitFailed)?
        .map_err(|error| {
            tracing::warn!(%error, "couldn't remove a file a restore takes away");
            GitFailed
        })?;
    repo.restore(commit, &rest).await?;
    Ok(u32::try_from(files).unwrap_or(u32::MAX))
}

/// Removes `paths`, files the checkpoint didn't have, and each folder of
/// the worktree they leave empty. The backup holds them.
fn remove_added(worktree: &Path, paths: &[PathBuf]) -> io::Result<()> {
    for path in paths {
        if let Err(error) = fs::remove_file(path)
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(error);
        }
        let mut parent = path.parent();
        while let Some(dir) = parent.filter(|dir| dir.starts_with(worktree) && *dir != worktree) {
            if fs::remove_dir(dir).is_err() {
                break;
            }
            parent = dir.parent();
        }
    }
    Ok(())
}

/// Each open Session of `workspace` gets a `checkpoint_restored` notice,
/// and its next turn a note of the turn its files went back before.
async fn tell(shared: &Arc<Shared>, workspace: WorkspaceId, turn: TurnId) {
    let prompts = prompts::of(shared, &sessions_of(shared, workspace, true));
    for session in sessions_of(shared, workspace, false) {
        let before = prompts::restored_turn(&prompts, session, turn);
        lock(&shared.agent.checkpoints.restored).insert(session, before);
        crate::sessions::note(shared, session, SessionNotice::CheckpointRestored { turn }).await;
    }
}

/// Branches the conversation of the Session whose prompt took `turn`'s
/// checkpoint, at that prompt, through `BranchSession`'s own path. `None`
/// when no prompt took it (a backup) or the branch failed; the files are
/// back either way.
async fn branch_at(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    turn: TurnId,
) -> Option<SessionSummary> {
    let prompts = prompts::of(shared, &sessions_of(shared, workspace, false));
    let prompt = prompts.iter().find(|prompt| prompt.checkpoint == turn)?;
    let (session, at): (SessionId, _) = (prompt.session, TimelineSeq(prompt.seq));
    match crate::sessions::handle(
        shared,
        Request::BranchSession {
            session,
            at,
            id: None,
        },
    )
    .await
    {
        Ok(Response::SessionStarted { summary }) => Some(summary),
        Ok(other) => {
            tracing::warn!(?other, "a restore's branch answered something else");
            None
        }
        Err(failure) => {
            tracing::warn!(%session, ?failure, "a restore's branch didn't open");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::remove_added;

    #[test]
    fn a_removed_file_takes_the_folders_it_leaves_empty_but_never_the_worktree() {
        let worktree = tempfile::tempdir().unwrap();
        let root = worktree.path();
        fs::create_dir_all(root.join("new/deep")).unwrap();
        fs::create_dir_all(root.join("kept")).unwrap();
        fs::write(root.join("new/deep/c.txt"), "c").unwrap();
        fs::write(root.join("kept/c.txt"), "c").unwrap();
        fs::write(root.join("kept/other.txt"), "o").unwrap();
        fs::write(root.join("top.txt"), "t").unwrap();

        let removed = remove_added(
            root,
            &[
                root.join("new/deep/c.txt"),
                root.join("kept/c.txt"),
                root.join("top.txt"),
                root.join("gone.txt"),
            ],
        );

        removed.unwrap();
        assert!(!root.join("new").exists());
        assert!(root.join("kept/other.txt").exists());
        assert!(!root.join("kept/c.txt").exists());
        assert!(root.exists());
    }
}
