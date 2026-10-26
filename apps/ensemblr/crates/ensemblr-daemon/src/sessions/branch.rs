//! Session branches (spec 6, plan §3.6): a new Session that keeps a
//! Session's timeline up to one of its user prompts, on a Harness that can
//! fork its conversation there (`Backend::branch`). The point a branch
//! forks at comes from the prompt's kept replay, in `branch_points`; the
//! parent's rows before the prompt are copied in the transaction that
//! records the branch, so it opens with its history.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{BranchOrigin, HarnessSessionId, SessionId, SessionRecord, WorkspaceId};
use ensemblr_harness::{BranchPoint, Session, SessionStart, StartError};
use ensemblr_protocol::{Failure, Response, SessionState};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::actor::{self, Spawn};
use super::harness::{HarnessBackend, HarnessSession};
use super::launch::{self, Launch};
use super::{Position, open};
use crate::control::launch::Caller;
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::store::StoreError;
use crate::workspaces;

/// The `seq` under which `branch_points` keeps where a Session's last turn
/// left the conversation (`Change::Tail`). No entry has it: entries count
/// from 1.
pub(super) const TAIL: u64 = 0;

/// Records that a branch at the prompt `point.0` of `session` forks at
/// `point.1`.
pub(super) fn put_point(
    sql: &Transaction<'_>,
    session: SessionId,
    point: Option<&(u64, String)>,
) -> Result<(), StoreError> {
    if let Some((seq, point)) = point {
        sql.execute(
            "INSERT OR REPLACE INTO branch_points (session, seq, point) VALUES (?1, ?2, ?3)",
            params![session.to_string(), seq_value(*seq)?, point],
        )?;
    }
    Ok(())
}

fn seq_value(seq: u64) -> Result<i64, StoreError> {
    i64::try_from(seq).map_err(|error| StoreError::Encode(error.to_string()))
}

/// Where `session`'s last turn left the conversation, if it was kept.
pub(super) fn tail(sql: &Connection, session: SessionId) -> Result<Option<String>, StoreError> {
    Ok(sql
        .query_row(
            "SELECT point FROM branch_points WHERE session = ?1 AND seq = ?2",
            params![session.to_string(), seq_value(TAIL)?],
            |row| row.get(0),
        )
        .optional()?)
}

/// The prompt at `at` of `session`, and where a branch there forks:
/// `Ok(None)` when the entry isn't a prompt.
fn prompt_at(
    sql: &Connection,
    session: SessionId,
    at: TimelineSeq,
) -> Result<Option<(TimelineEntry, Option<String>)>, StoreError> {
    let id = session.to_string();
    let seq = seq_value(at.0)?;
    let body: Option<String> = sql
        .query_row(
            "SELECT body FROM timeline WHERE session = ?1 AND seq = ?2",
            params![id, seq],
            |row| row.get(0),
        )
        .optional()?;
    let Some(body) = body else {
        return Ok(None);
    };
    let entry: TimelineEntry =
        serde_json::from_str(&body).map_err(|error| StoreError::Encode(error.to_string()))?;
    if !matches!(entry.kind, EntryKind::UserPrompt { .. }) {
        return Ok(None);
    }
    let point = sql
        .query_row(
            "SELECT point FROM branch_points WHERE session = ?1 AND seq = ?2",
            params![id, seq],
            |row| row.get(0),
        )
        .optional()?;
    Ok(Some((entry, point)))
}

/// The last turn of the rows before `at`.
fn turn_before(sql: &Connection, session: SessionId, at: TimelineSeq) -> Result<u32, StoreError> {
    Ok(sql.query_row(
        "SELECT COALESCE(MAX(turn), 0) FROM timeline WHERE session = ?1 AND seq < ?2",
        params![session.to_string(), seq_value(at.0)?],
        |row| row.get(0),
    )?)
}

/// Copies `from`'s rows before `at`, and their prompts' branch points, to
/// `to`. Its tail isn't the branch's: the branch's is where it forks.
fn copy(
    sql: &Transaction<'_>,
    from: SessionId,
    to: SessionId,
    at: TimelineSeq,
) -> Result<(), StoreError> {
    let (from, to, at) = (from.to_string(), to.to_string(), seq_value(at.0)?);
    sql.execute(
        "INSERT INTO timeline (session, seq, turn, kind, parent_call, harness_ref, body, at)
         SELECT ?2, seq, turn, kind, parent_call, harness_ref, body, at
         FROM timeline WHERE session = ?1 AND seq < ?3",
        params![from, to, at],
    )?;
    sql.execute(
        "INSERT INTO branch_points (session, seq, point)
         SELECT ?2, seq, point FROM branch_points WHERE session = ?1 AND seq > 0 AND seq < ?3",
        params![from, to, at],
    )?;
    Ok(())
}

/// What a branch starts from.
struct Fork {
    workspace: WorkspaceId,
    parent: SessionRecord,
    /// The Harness's point a fork keeps up to; `None` at the first prompt,
    /// which keeps nothing.
    point: Option<String>,
    /// The parent's last turn before the prompt.
    turn: u32,
}

/// `session`'s record and where a branch at `at` forks, checked: a
/// Harness that branches, and a prompt at `at` that has a point or comes
/// first.
fn fork(
    shared: &Shared,
    session: SessionId,
    at: TimelineSeq,
) -> Result<(Fork, HarnessBackend), Failure> {
    let (workspace, parent) = super::recorded(shared, session)?;
    if parent.closed {
        return Err(Failure::SessionClosed { session });
    }
    let harness = parent.harness;
    let backend = shared
        .sessions
        .harnesses
        .backend(harness)
        .ok_or(Failure::HarnessUnavailable { harness })?;
    if !backend.can_branch() {
        return Err(Failure::BranchUnsupported { harness });
    }
    shared.sessions.writer.flush(shared);
    let (found, turn) = shared
        .state
        .store()
        .read(|sql| Ok((prompt_at(sql, session, at)?, turn_before(sql, session, at)?)))
        .map_err(|error| workspaces::internal(&error))?;
    let missing = Failure::BranchPointMissing { seq: at };
    let (_, point) = found.ok_or_else(|| missing.clone())?;
    // A later prompt needs the Harness's point, and its conversation.
    let forkable = match &point {
        Some(_) => parent.harness_session.is_some(),
        None => turn == 0,
    };
    if !forkable {
        return Err(missing);
    }
    let fork = Fork {
        workspace,
        parent,
        point,
        turn,
    };
    Ok((fork, backend))
}

/// `BranchSession` → `SessionStarted`.
pub(super) async fn branch(
    shared: &Arc<Shared>,
    session: SessionId,
    at: TimelineSeq,
) -> Result<Response, Failure> {
    if let Ok((_, parent)) = super::recorded(shared, session) {
        shared.sessions.harnesses.probed(Some(parent.harness)).await;
    }
    let (fork, backend) = fork(shared, session, at)?;
    let harness = fork.parent.harness;
    let id = SessionId::from_uuid(uuid::Uuid::now_v7());
    let launch = Launch {
        model: open::harness_model(&fork.parent),
        thinking: fork.parent.thinking,
        // A branch starts with no linked directories and its modes off,
        // and as a root of its own (phase 12).
        linked: Vec::new(),
        control: Some(Caller {
            session: id,
            harness,
            lineage: Lineage::ROOT,
        }),
    };
    let settings = launch::settings(shared, fork.workspace, launch)?;
    let own = HarnessSessionId::from_uuid(id.uuid()).to_base();
    let started = match (fork.parent.harness_session, fork.point.clone()) {
        (Some(from), Some(point)) => {
            let point = BranchPoint(point);
            backend.branch(&settings, from.to_base(), point, own).await
        }
        _ => backend.start(&settings, SessionStart::New(own)).await,
    };
    let mut started = started.map_err(|error| match error {
        StartError::BranchUnsupported => Failure::BranchUnsupported { harness },
        error => {
            tracing::warn!(%session, harness = harness.word(), %error, "a branch didn't start");
            Failure::HarnessStartFailed { harness }
        }
    })?;
    crate::control::launch::ready(&mut started, harness).await;
    let origin = BranchOrigin { session, at };
    let worktree = settings.working_directory;
    open_branch(shared, &fork, origin, id, started, worktree)
}

/// Records the branch `id` of `fork` at `origin`, with the parent's rows
/// before it, and starts its actor on `started`.
fn open_branch(
    shared: &Arc<Shared>,
    fork: &Fork,
    origin: BranchOrigin,
    id: SessionId,
    started: HarnessSession,
    worktree: PathBuf,
) -> Result<Response, Failure> {
    let (workspace, harness) = (fork.workspace, fork.parent.harness);
    // A fork holds its history, so a restart resumes it, never starts it
    // new; a branch at the first prompt holds nothing yet.
    let resumable = fork.point.is_some();
    let record = SessionRecord {
        thinking: fork.parent.thinking,
        harness_session: Some(HarnessSessionId::of(started.session_id())),
        resumable,
        branch_of: Some(origin),
        ..SessionRecord::opened(harness, fork.parent.model.clone())
    };
    let opened = WorkspaceEvent::SessionOpened {
        session: id,
        harness,
        model: record.model.clone(),
        thinking: record.thinking,
        harness_session: record.harness_session,
        branch_of: record.branch_of,
        modes: record.modes,
        lineage: record.lineage,
    };
    let tail = fork.point.clone().map(|point| (TAIL, point));
    workspaces::record(shared, workspace, &opened, |sql| {
        copy(sql, origin.session, id, origin.at)?;
        put_point(sql, id, tail.as_ref())
    })?;
    if resumable {
        let event = WorkspaceEvent::SessionResumable { session: id };
        workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    }
    let position = Position {
        seq: origin.at.0.saturating_sub(1),
        turn: fork.turn,
    };
    if position.seq > 0 {
        super::edit::read_through(shared, workspace, id, position.seq)?;
    }
    let state = SessionState::Idle;
    let feed = Arc::new(SessionFeed::new(id, workspace, record, state, true));
    shared.live.hub.put_session(Arc::clone(&feed));
    let spawn = Spawn {
        id,
        workspace,
        harness,
        worktree,
        position,
        resumable,
        can_branch: true,
    };
    actor::spawn(shared, &spawn, started, Arc::clone(&feed));
    Ok(Response::SessionStarted {
        summary: feed.summary(),
    })
}
