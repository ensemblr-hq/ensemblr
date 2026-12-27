//! Checkpoints (phase 11, Builder C; GLOSSARY; Ensemblr 0.2 ADR 0012): one
//! private ref per turn, `refs/ensemblr/checkpoints/<workspace>/<turn>`
//! (`ensemblr_core::checkpoint`), taken as each turn starts through a
//! temporary index copied from the user's (which is never written), with
//! untracked files and without ignored ones or `.context/`, committed
//! with `--no-gpg-sign` and Ensemblr's own identity, the ref created with
//! `core.hooksPath=/dev/null`. Builder C's plumbing lives under this
//! module (`plumbing`); it adds nothing to `git::cli`, whose `git` it
//! calls. Which prompt took each checkpoint is the timeline's (`prompts`).
//!
//! A restore is refused while any of the Workspace's turns runs; it takes a
//! backup checkpoint first, then writes the checkpoint's files back as
//! unstaged changes, untracked ones included, leaving the index and HEAD
//! alone and every Harness's own files untouched (`restore`). Pruning
//! keeps the newest 200 per Workspace once it passes 220, and never
//! touches a Workspace id the daemon doesn't know (Ensemblr 0.2's refs
//! share the clone, ADR 0106, 0107): it lists only its own Workspace's.

mod plumbing;
mod prompts;
mod restore;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use ensemblr_core::checkpoint::{
    CheckpointProblem, KEEP, PRUNE_AT, REF_ROOT, TurnId, parse_ref, ref_name,
};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    AgentFailure, AgentResponse, CheckpointInfo, CheckpointPreview, Failure, FileChange,
    FileStatus, Response,
};

use self::plumbing::{GitFailed, Listed, Repo};
pub(crate) use self::restore::{restore, turns_running};
use crate::git::WorkspaceGit;
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// What restores left for the Sessions' next turns to say, and which
/// Workspaces are being pruned.
#[derive(Debug, Default)]
pub(crate) struct Checkpoints {
    /// The turn each Session's files went back to before, until its next
    /// turn's preamble says so.
    restored: Mutex<HashMap<SessionId, u32>>,
    /// Workspaces whose refs a prune is deleting now.
    pruning: Mutex<HashSet<WorkspaceId>>,
}

/// What a restore's backup says it is, where a turn's names its Session.
const BACKUP: &str = "kind=restore-backup";

/// Records `workspace`'s files as `session`'s turn `turn` starts, within
/// `Config::checkpoint_limit`; prunes after, off the
/// turn's path. The checkpoint taken, `turn`, or `None` when none was: a
/// Workspace with no worktree runs no turn, and a Session in a Child worktree
/// has none to offer, since a checkpoint restores the root's files (ADR
/// 0205).
///
/// # Errors
///
/// The [`CheckpointProblem`]: the turn goes ahead with a
/// `checkpoint_failed` notice.
pub(crate) async fn capture(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    turn: TurnId,
) -> Result<Option<TurnId>, CheckpointProblem> {
    let Ok(git) = workspaces::git(shared, workspace) else {
        return Ok(None);
    };
    let in_child = shared
        .state
        .records()
        .session(session)
        .is_some_and(|(_, record)| record.worktree.is_some());
    if in_child {
        return Ok(None);
    }
    let repo = repo(shared, &git);
    let limit = shared.config.checkpoint_limit;
    let message = subject(workspace, turn, Some(session));
    match tokio::time::timeout(limit, take(repo, &ref_name(workspace, turn), &message)).await {
        Err(_) => {
            tracing::warn!(%workspace, %turn, "a checkpoint took too long; the turn goes ahead");
            Err(CheckpointProblem::TimedOut)
        }
        Ok(Err(GitFailed)) => Err(CheckpointProblem::Git),
        Ok(Ok(_)) => {
            prune_later(shared, workspace);
            Ok(Some(turn))
        }
    }
}

/// `ListCheckpoints` → `Agent(Checkpoints)`, newest first, each with how
/// many files restoring it would change now.
pub(crate) async fn list(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: Option<SessionId>,
) -> Result<Response, Failure> {
    let git = workspaces::git(shared, workspace)?;
    let repo = repo(shared, &git);
    let mut refs = listed(&repo, workspace).await.map_err(|_| failed())?;
    if let Some(session) = session {
        refs.retain(|checkpoint| checkpoint.session == Some(session));
    }
    let prompts = prompts::of(shared, &sessions_of(shared, workspace, true));
    let trees: Vec<&str> = refs.iter().map(|one| one.listed.tree.as_str()).collect();
    let counts = match repo.state_tree().await {
        Ok(now) if !trees.is_empty() => repo.counts(&trees, &now).await.ok(),
        _ => None,
    };
    let checkpoints = refs
        .iter()
        .map(|one| CheckpointInfo {
            turn: one.turn,
            session: one.session,
            prompt: prompts
                .iter()
                .find(|prompt| prompt.checkpoint == one.turn)
                .map(|prompt| prompt.line.clone())
                .unwrap_or_default(),
            at: taken_at(one.turn),
            files: counts
                .as_ref()
                .map(|counts| counts.get(&one.listed.tree).copied().unwrap_or(0)),
        })
        .collect();
    Ok(Response::Agent(AgentResponse::Checkpoints { checkpoints }))
}

/// `PreviewCheckpoint` → `Agent(Preview)`: each file a restore would write
/// back or remove, as its change from the checkpoint to now, and how many
/// commits were made since.
pub(crate) async fn preview(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    turn: TurnId,
) -> Result<Response, Failure> {
    let git = workspaces::git(shared, workspace)?;
    let repo = repo(shared, &git);
    let commit = repo
        .resolve(&ref_name(workspace, turn))
        .await
        .ok_or_else(|| not_found(turn))?;
    let now = repo.state_tree().await.map_err(|_| failed())?;
    let changes = repo.diff(&commit, &now).await.map_err(|_| failed())?;
    let files = changes
        .iter()
        .map(|(status, path)| FileChange {
            path: String::from_utf8_lossy(path).into_owned(),
            status: match status {
                b'A' => FileStatus::Added,
                b'D' => FileStatus::Deleted,
                _ => FileStatus::Modified,
            },
            lines: None,
        })
        .collect();
    let commits_since = repo.commits_since(&commit).await;
    Ok(Response::Agent(AgentResponse::Preview {
        preview: CheckpointPreview {
            files,
            commits_since,
        },
    }))
}

/// `workspace` is deleted for good: its checkpoint refs in the checkout at
/// `repo` go (archiving keeps them).
pub(crate) async fn forget(shared: &Arc<Shared>, repo: &Path, workspace: WorkspaceId) {
    let repo = Repo {
        config: &shared.config,
        worktree: repo,
        git_dir: repo,
    };
    let names = match repo.refs(&prefix(workspace)).await {
        Ok(refs) => refs
            .into_iter()
            .map(|listed| listed.name)
            .collect::<Vec<_>>(),
        Err(GitFailed) => return,
    };
    if repo.delete_refs(&names).await.is_err() {
        tracing::warn!(%workspace, "a deleted Workspace's checkpoints stay");
    }
}

/// The turn number `session`'s files were last restored to before, which
/// each turn's preamble says until [`restore_told`].
pub(crate) fn restored(shared: &Shared, session: SessionId) -> Option<u32> {
    lock(&shared.agent.checkpoints.restored)
        .get(&session)
        .copied()
}

/// Forgets that `session`'s files were restored to before `turn`, once it
/// was told; a restore made since stays to be said.
pub(crate) fn restore_told(shared: &Shared, session: SessionId, turn: u32) {
    let mut restored = lock(&shared.agent.checkpoints.restored);
    if restored.get(&session) == Some(&turn) {
        restored.remove(&session);
    }
}

/// A checkpoint ref of a Workspace the daemon knows.
#[derive(Debug, Clone)]
struct Checkpoint {
    turn: TurnId,
    session: Option<SessionId>,
    listed: Listed,
}

fn repo<'a>(shared: &'a Shared, git: &'a WorkspaceGit) -> Repo<'a> {
    Repo {
        config: &shared.config,
        worktree: &git.worktree,
        git_dir: &git.git_dir,
    }
}

/// Snapshots the files, commits them with `message` and creates `name`
/// there: the commit.
async fn take(repo: Repo<'_>, name: &str, message: &str) -> Result<String, GitFailed> {
    let tree = repo.state_tree().await?;
    let commit = repo.commit(&tree, message).await?;
    repo.create_ref(name, &commit).await?;
    Ok(commit)
}

/// The checkpoint commit's subject: whose turn took it, or that it is a
/// restore's backup.
fn subject(workspace: WorkspaceId, turn: TurnId, session: Option<SessionId>) -> String {
    match session {
        Some(session) => format!("ensemblr checkpoint {workspace}/{turn} session={session}"),
        None => format!("ensemblr checkpoint {workspace}/{turn} {BACKUP}"),
    }
}

/// Where `workspace`'s refs are.
fn prefix(workspace: WorkspaceId) -> String {
    format!("{REF_ROOT}/{workspace}/")
}

/// `workspace`'s checkpoints, newest first; a ref whose turn isn't an id
/// is left out (and alone).
async fn listed(repo: &Repo<'_>, workspace: WorkspaceId) -> Result<Vec<Checkpoint>, GitFailed> {
    let mut checkpoints: Vec<Checkpoint> = repo
        .refs(&prefix(workspace))
        .await?
        .into_iter()
        .filter_map(|listed| {
            let (of, turn) = parse_ref(&listed.name)?;
            let session = listed
                .subject
                .rsplit(' ')
                .next()
                .and_then(|word| word.strip_prefix("session="))
                .and_then(|id| id.parse().ok());
            (of == workspace).then_some(Checkpoint {
                turn,
                session,
                listed,
            })
        })
        .collect();
    checkpoints.sort_by_key(|checkpoint| std::cmp::Reverse(checkpoint.turn.uuid()));
    Ok(checkpoints)
}

/// After a capture: prunes `workspace`'s checkpoints in the background,
/// one prune per Workspace at a time.
fn prune_later(shared: &Arc<Shared>, workspace: WorkspaceId) {
    if !lock(&shared.agent.checkpoints.pruning).insert(workspace) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        prune(&shared, workspace).await;
        lock(&shared.agent.checkpoints.pruning).remove(&workspace);
    });
}

/// Past [`PRUNE_AT`], deletes all but the newest [`KEEP`] of
/// `workspace`'s checkpoints, in one batch.
async fn prune(shared: &Shared, workspace: WorkspaceId) {
    let Ok(git) = workspaces::git(shared, workspace) else {
        return;
    };
    let repo = repo(shared, &git);
    let Ok(checkpoints) = listed(&repo, workspace).await else {
        return;
    };
    if checkpoints.len() <= PRUNE_AT {
        return;
    }
    let old: Vec<String> = checkpoints
        .iter()
        .skip(KEEP)
        .map(|checkpoint| checkpoint.listed.name.clone())
        .collect();
    if repo.delete_refs(&old).await.is_ok() {
        tracing::info!(%workspace, pruned = old.len(), "pruned checkpoints");
    } else {
        tracing::warn!(%workspace, "couldn't prune checkpoints");
    }
}

/// When `turn`'s checkpoint was taken: its id's time, in milliseconds.
fn taken_at(turn: TurnId) -> i64 {
    turn.uuid().get_timestamp().map_or(0, |stamp| {
        let (seconds, nanos) = stamp.to_unix();
        i64::try_from(seconds)
            .unwrap_or(i64::MAX)
            .saturating_mul(1000)
            .saturating_add(i64::from(nanos / 1_000_000))
    })
}

/// `workspace`'s Sessions; with `closed`, the closed ones too.
fn sessions_of(shared: &Shared, workspace: WorkspaceId, closed: bool) -> Vec<SessionId> {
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
                .filter(|(_, record)| closed || !record.closed)
                .map(|(id, _)| *id)
                .collect()
        })
        .unwrap_or_default()
}

fn not_found(turn: TurnId) -> Failure {
    Failure::Agent(AgentFailure::CheckpointNotFound { turn })
}

const fn failed() -> Failure {
    Failure::Agent(AgentFailure::CheckpointFailed)
}
