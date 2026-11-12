//! Linked directories (phase 11, Builder C; GLOSSARY; Ensemblr 0.2 ADR
//! 0047 §6): a per-chat read grant, kept in the local table
//! `session_links` (the store's `LOCAL_V8`; paths are per Machine, Q14),
//! at most `ensemblr_core::links::MAX_LINKS`, each checked by
//! `ensemblr_core::links::checked` and on disk (absolute, there, a
//! directory, not `/`, not in the worktree).
//!
//! Claude Code gets them as `--add-dir` (`SpawnSettings::
//! additional_directories`, through [`for_launch`]); Codex and Pi only by
//! the preamble's block. A change applies before the next send: a running
//! turn isn't interrupted (`pending`), and when the running Harness's set
//! differs, [`settle`] stops its actor so the send resumes the
//! conversation with the new set. Every Harness is stopped alike, so
//! nothing here knows which one reads the set (ADR 0110).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ensemblr_core::links::{LinkProblem, MAX_LINKS, RECENTS, checked};
use ensemblr_core::timeline::SessionNotice;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{AgentFailure, AgentResponse, Failure, Response, SessionState};
use rusqlite::params;

use crate::shared::Shared;
use crate::state::lock;
use crate::store::{self, StoreError};
use crate::workspaces;

/// Each Session's linked directories as the store has them, and the set
/// each Harness was last started with, by Session.
#[derive(Debug, Default)]
pub(crate) struct Links {
    /// Read from the store once per Session, then kept with it.
    sets: Mutex<HashMap<SessionId, Vec<PathBuf>>>,
    /// What [`for_launch`] last gave each Session's Harness.
    launched: Mutex<HashMap<SessionId, Vec<PathBuf>>>,
    /// Each set as the disk resolves it ([`real`]), worked out once.
    real: Mutex<HashMap<SessionId, Vec<PathBuf>>>,
}

/// Whether a Session in `state` runs a turn, or waits for the user in one:
/// what holds a link change back, and a restore (`checkpoints`).
pub(crate) const fn working(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Starting
            | SessionState::Running
            | SessionState::AwaitingApproval
            | SessionState::AwaitingAnswer
    )
}

/// `SetLinkedDirectories` → `Agent(Linked)`.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    session: SessionId,
    dirs: Vec<PathBuf>,
) -> Result<Response, Failure> {
    let worktree = worktree_of(shared, session)?;
    let dirs = tokio::task::spawn_blocking(move || valid(&worktree, dirs))
        .await
        .map_err(|error| {
            tracing::warn!(%error, "checking linked directories failed");
            Failure::Internal
        })??;
    keep(shared, session, &dirs)?;
    let pending = shared
        .live
        .hub
        .session(session)
        .is_some_and(|feed| working(feed.summary().state));
    publish(shared, session, &dirs, pending);
    Ok(Response::Agent(AgentResponse::Linked { dirs, pending }))
}

/// `ListLinkedRecents` → `Agent(Recents)`.
pub(crate) fn recents(shared: &Shared) -> Result<Response, Failure> {
    let limit = i64::try_from(RECENTS).unwrap_or(i64::MAX);
    let dirs = shared
        .state
        .store()
        .read(|sql| {
            let mut select = sql.prepare(
                "SELECT path FROM session_links GROUP BY path ORDER BY MAX(added_at) DESC, path LIMIT ?1",
            )?;
            let paths = select
                .query_map([limit], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(paths.into_iter().map(PathBuf::from).collect())
        })
        .map_err(|error| workspaces::internal(&error))?;
    Ok(Response::Agent(AgentResponse::Recents { dirs }))
}

/// A new Session of `workspace` opens with `dirs` (`NewSession.linked`),
/// checked and recorded before its Harness starts.
///
/// # Errors
///
/// `agent` `linked_directory_invalid` or `too_many_linked_directories`.
pub(crate) fn opened(
    shared: &Shared,
    session: SessionId,
    workspace: WorkspaceId,
    dirs: &[PathBuf],
) -> Result<(), Failure> {
    if dirs.is_empty() {
        return Ok(());
    }
    let worktree = workspaces::live_worktree(shared, workspace)?;
    let dirs = valid(&worktree, dirs.to_vec())?;
    keep(shared, session, &dirs)
}

/// `session`'s linked directories now, in order. Its feed's detail is
/// brought in line, so the composer's linked row shows them.
pub(crate) fn dirs(shared: &Shared, session: SessionId) -> Vec<PathBuf> {
    let dirs = current(shared, session);
    if let Some(feed) = shared.live.hub.session(session)
        && feed.detail().linked != dirs
    {
        feed.update_detail(|detail| detail.linked.clone_from(&dirs));
    }
    dirs
}

/// Runs once the daemon's state is open: every recorded Session's set into
/// its feed's detail, so a linked row shows before the next send.
pub(crate) fn started(shared: &Shared) {
    let read = shared.state.store().read(|sql| {
        let mut select =
            sql.prepare("SELECT session, path FROM session_links ORDER BY session, position")?;
        let rows = select
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    });
    let rows = read.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read the linked directories");
        Vec::new()
    });
    let mut sets: HashMap<SessionId, Vec<PathBuf>> = HashMap::new();
    for (session, path) in rows {
        if let Ok(session) = session.parse() {
            sets.entry(session).or_default().push(PathBuf::from(path));
        }
    }
    for (session, dirs) in &sets {
        publish(shared, *session, dirs, false);
    }
    lock(&shared.agent.links.sets).extend(sets);
}

/// What `session`'s Harness starts with, remembered as the set it runs
/// with.
pub(crate) fn for_launch(shared: &Shared, session: SessionId) -> Vec<PathBuf> {
    let dirs = current(shared, session);
    lock(&shared.agent.links.launched).insert(session, dirs.clone());
    dirs
}

/// Before a message is delivered: when no turn runs and the running
/// Harness's set differs from `session`'s, stops its actor, so the send
/// starts it again, resumed, with the new set, and notes in the timeline
/// that the change applies from this turn on.
///
/// # Errors
///
/// None yet: a Harness that won't stop has ended already.
pub(crate) async fn settle(shared: &Arc<Shared>, session: SessionId) -> Result<(), Failure> {
    let now = dirs(shared, session);
    if let Some(feed) = shared.live.hub.session(session) {
        if working(feed.summary().state) {
            return Ok(());
        }
        feed.update_detail(|detail| detail.links_pending = false);
    }
    let differs = lock(&shared.agent.links.launched)
        .get(&session)
        .is_some_and(|launched| *launched != now);
    if !differs {
        return Ok(());
    }
    lock(&shared.agent.links.launched).remove(&session);
    if crate::sessions::stop(shared, session).await {
        tracing::info!(%session, "restarting a Harness with new linked directories");
    }
    crate::sessions::note(shared, session, SessionNotice::LinkedDirectoriesApplied).await;
    Ok(())
}

/// `session`'s linked directories with links and aliases resolved
/// (`/tmp` is `/private/tmp` on macOS): what a write's resolved path is
/// checked against. A directory that is gone stays as linked.
pub(crate) fn real(shared: &Shared, session: SessionId) -> Vec<PathBuf> {
    if let Some(real) = lock(&shared.agent.links.real).get(&session) {
        return real.clone();
    }
    let real = canonical(current(shared, session));
    lock(&shared.agent.links.real).insert(session, real.clone());
    real
}

fn canonical(dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    dirs.into_iter()
        .map(|dir| fs::canonicalize(&dir).unwrap_or(dir))
        .collect()
}

/// `session`'s set: kept, else read from the store.
fn current(shared: &Shared, session: SessionId) -> Vec<PathBuf> {
    if let Some(dirs) = lock(&shared.agent.links.sets).get(&session) {
        return dirs.clone();
    }
    let read = shared.state.store().read(|sql| {
        let mut select =
            sql.prepare("SELECT path FROM session_links WHERE session = ?1 ORDER BY position")?;
        let paths = select
            .query_map([session.to_string()], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(paths.into_iter().map(PathBuf::from).collect::<Vec<_>>())
    });
    let dirs = read.unwrap_or_else(|error| {
        tracing::warn!(%session, %error, "couldn't read a Session's linked directories");
        Vec::new()
    });
    lock(&shared.agent.links.sets).insert(session, dirs.clone());
    dirs
}

/// The worktree of `session`'s Workspace, which must hold it open.
fn worktree_of(shared: &Shared, session: SessionId) -> Result<PathBuf, Failure> {
    let workspace = shared
        .state
        .records()
        .workspaces
        .values()
        .find_map(|entry| {
            let record = entry.workspace.sessions.get(&session)?;
            Some((entry.workspace.id, record.closed))
        });
    match workspace {
        None => Err(Failure::UnknownSession { session }),
        Some((_, true)) => Err(Failure::SessionClosed { session }),
        Some((workspace, false)) => workspaces::live_worktree(shared, workspace),
    }
}

/// `dirs`, each checked, normalised, and once, if a chat of the Workspace
/// at `worktree` may link them all.
fn valid(worktree: &Path, dirs: Vec<PathBuf>) -> Result<Vec<PathBuf>, Failure> {
    let mut kept: Vec<PathBuf> = Vec::with_capacity(dirs.len());
    let real_worktree = fs::canonicalize(worktree).unwrap_or_else(|_| worktree.to_owned());
    for path in dirs {
        let normal = checked(&path, worktree)
            .and_then(|normal| on_disk(normal, &real_worktree))
            .map_err(|reason| {
                Failure::Agent(AgentFailure::LinkedDirectoryInvalid {
                    path: path.clone(),
                    reason,
                })
            })?;
        if !kept.contains(&normal) {
            kept.push(normal);
        }
    }
    if kept.len() > MAX_LINKS {
        return Err(Failure::Agent(AgentFailure::TooManyLinkedDirectories {
            limit: u8::try_from(MAX_LINKS).unwrap_or(u8::MAX),
        }));
    }
    Ok(kept)
}

/// What only the disk says of `path`: that it is a directory, and not the
/// worktree through a symbolic link.
fn on_disk(path: PathBuf, real_worktree: &Path) -> Result<PathBuf, LinkProblem> {
    let metadata = fs::metadata(&path).map_err(|_| LinkProblem::Missing)?;
    if !metadata.is_dir() {
        return Err(LinkProblem::NotDirectory);
    }
    match fs::canonicalize(&path) {
        Ok(real) if real.starts_with(real_worktree) => Err(LinkProblem::InsideWorkspace),
        Ok(real) if real.parent().is_none() => Err(LinkProblem::Root),
        _ => Ok(path),
    }
}

/// Writes `dirs` as `session`'s whole set; a path it had keeps when it
/// was first linked, so the recents order by when each was picked.
fn keep(shared: &Shared, session: SessionId, dirs: &[PathBuf]) -> Result<(), Failure> {
    let now = chrono::Utc::now().timestamp_millis();
    let id = session.to_string();
    shared
        .state
        .store()
        .local(|sql| {
            let mut had: HashMap<String, i64> = HashMap::new();
            {
                let mut select =
                    sql.prepare("SELECT path, added_at FROM session_links WHERE session = ?1")?;
                for row in select.query_map([&id], |row| Ok((row.get(0)?, row.get(1)?)))? {
                    let (path, at) = row?;
                    had.insert(path, at);
                }
            }
            sql.execute("DELETE FROM session_links WHERE session = ?1", [&id])?;
            let mut insert = sql.prepare(
                "INSERT INTO session_links (session, position, path, added_at) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (position, dir) in dirs.iter().enumerate() {
                let path = store::text(dir)?;
                let at = had.get(path).copied().unwrap_or(now);
                let position = i64::try_from(position)
                    .map_err(|error| StoreError::Encode(error.to_string()))?;
                insert.execute(params![id, position, path, at])?;
            }
            Ok(())
        })
        .map_err(|error| workspaces::internal(&error))?;
    lock(&shared.agent.links.sets).insert(session, dirs.to_vec());
    lock(&shared.agent.links.real).insert(session, canonical(dirs.to_vec()));
    Ok(())
}

/// Puts `dirs` in `session`'s detail, `pending` while a turn runs.
fn publish(shared: &Shared, session: SessionId, dirs: &[PathBuf], pending: bool) {
    if let Some(feed) = shared.live.hub.session(session) {
        feed.update_detail(|detail| {
            detail.linked = dirs.to_vec();
            detail.links_pending = pending;
        });
    }
}
