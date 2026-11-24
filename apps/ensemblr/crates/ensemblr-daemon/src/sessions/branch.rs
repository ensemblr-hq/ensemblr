//! Session branches (spec 6, plan §3.6): a new Session that keeps a
//! Session's timeline up to one of its user prompts, on a Harness that can
//! fork its conversation there (`Backend::branch`). The point a branch
//! forks at comes from the prompt's kept replay, in `branch_points`; the
//! parent's rows before the prompt are copied in the transaction that
//! records the branch, so it opens with its history.

use std::sync::Arc;

use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{BranchOrigin, HarnessSessionId, SessionId, SessionRecord, WorkspaceId};
use ensemblr_harness::{BranchPoint, SessionStart, StartError};
use ensemblr_protocol::{Failure, Response, SessionState};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::actor::{self, Spawn};
use super::harness::HarnessBackend;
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

/// `BranchSession` → `SessionStarted`. The branch is recorded, with the
/// parent's rows before the prompt, and its summary published before its
/// Harness starts, the slow step (about 2 s for Claude Code), so the app's
/// tab for it fills in at once. A message sent to it meanwhile waits for
/// the Harness, as a reopening Session's does; a Harness that doesn't
/// start leaves the branch closed.
pub(super) async fn branch(
    shared: &Arc<Shared>,
    session: SessionId,
    at: TimelineSeq,
    id: Option<SessionId>,
) -> Result<Response, Failure> {
    let clock = std::time::Instant::now();
    if let Ok((_, parent)) = super::recorded(shared, session) {
        shared.sessions.harnesses.probed(Some(parent.harness)).await;
    }
    let probed = clock.elapsed();
    let (fork, backend) = fork(shared, session, at)?;
    let id = match id {
        Some(id) if open::taken(shared, id) => {
            return Err(Failure::InvalidRequest {
                field: "id".to_owned(),
            });
        }
        Some(id) => id,
        None => SessionId::from_uuid(uuid::Uuid::now_v7()),
    };
    let harness = fork.parent.harness;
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
        // A branch runs where its parent does.
        worktree: fork.parent.worktree,
    };
    let settings = launch::settings(shared, fork.workspace, launch)?;
    // Held until the actor runs: a send to the branch waits here.
    let _one = shared.sessions.reopening(id).await;
    let origin = BranchOrigin { session, at };
    let feed = record_branch(shared, &fork, origin, id, backend.picks_id())?;
    let recorded = clock.elapsed();
    let own = HarnessSessionId::from_uuid(id.uuid()).to_base();
    let started = match (fork.parent.harness_session, fork.point.clone()) {
        (Some(from), Some(point)) => {
            let point = BranchPoint(point);
            backend.branch(&settings, from.to_base(), point, own).await
        }
        _ => backend.start(&settings, SessionStart::New(own)).await,
    };
    let mut started = match started {
        Ok(started) => started,
        Err(error) => {
            abandon(shared, fork.workspace, id, &feed)?;
            return Err(match error {
                StartError::BranchUnsupported => Failure::BranchUnsupported { harness },
                error => {
                    tracing::warn!(%session, harness = harness.word(), %error, "a branch didn't start");
                    Failure::HarnessStartFailed { harness }
                }
            });
        }
    };
    if backend.picks_id() {
        open::named(shared, fork.workspace, id, &started)?;
    }
    let launched = clock.elapsed();
    crate::control::launch::ready(&mut started, harness).await;
    let connected = clock.elapsed();
    feed.set_state(&shared.live.hub, SessionState::Idle);
    let spawn = Spawn {
        id,
        workspace: fork.workspace,
        harness,
        worktree: settings.working_directory,
        position: position(&fork, origin),
        resumable: fork.point.is_some(),
        can_branch: true,
    };
    actor::spawn(shared, &spawn, started, Arc::clone(&feed));
    tracing::info!(
        %session,
        harness = harness.word(),
        probe_ms = probed.as_millis(),
        record_ms = recorded.saturating_sub(probed).as_millis(),
        start_ms = launched.saturating_sub(recorded).as_millis(),
        ready_ms = connected.saturating_sub(launched).as_millis(),
        "a branch opened"
    );
    Ok(Response::SessionStarted {
        summary: feed.summary(),
    })
}

/// Where branch `fork` at `origin` takes up its parent's timeline.
fn position(fork: &Fork, origin: BranchOrigin) -> Position {
    Position {
        seq: origin.at.0.saturating_sub(1),
        turn: fork.turn,
    }
}

/// Records the branch `id` of `fork` at `origin`, with the parent's rows
/// before it, and publishes its feed, `Starting` until its Harness runs.
/// `picks`: its Harness names its conversation itself, once started.
fn record_branch(
    shared: &Arc<Shared>,
    fork: &Fork,
    origin: BranchOrigin,
    id: SessionId,
    picks: bool,
) -> Result<Arc<SessionFeed>, Failure> {
    let (workspace, harness) = (fork.workspace, fork.parent.harness);
    // A fork holds its history, so a restart resumes it, never starts it
    // new; a branch at the first prompt holds nothing yet.
    let resumable = fork.point.is_some();
    let own = HarnessSessionId::from_uuid(id.uuid());
    let record = SessionRecord {
        thinking: fork.parent.thinking,
        harness_session: (!picks).then_some(own),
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
        worktree: record.worktree,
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
    let seq = position(fork, origin).seq;
    if seq > 0 {
        super::edit::read_through(shared, workspace, id, seq)?;
    }
    let state = SessionState::Starting;
    let feed = Arc::new(SessionFeed::new(id, workspace, record, state, true));
    shared.live.hub.put_session(Arc::clone(&feed));
    Ok(feed)
}

/// Closes the branch `id`, recorded before its Harness failed to start, so
/// its tab goes and nothing tries to resume a conversation that never was.
fn abandon(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    id: SessionId,
    feed: &SessionFeed,
) -> Result<(), Failure> {
    // Untimed, so the Closed tabs list leaves out a branch that never ran.
    let event = WorkspaceEvent::SessionClosed {
        session: id,
        at: None,
    };
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    feed.set_state(&shared.live.hub, SessionState::Closed);
    Ok(())
}
