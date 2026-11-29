//! The last completed runs for each command and folder on this Machine.

use std::path::Path;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{JobHistory, JobState, PastOutcome, PastRun};
use rusqlite::{OptionalExtension as _, params};
use sha2::{Digest as _, Sha256};

use super::Job;
use crate::shared::Shared;
use crate::store::{Store, StoreError};

/// The local run history. The index also serves Workspace deletion.
pub(crate) const MIGRATION: &str = r"
CREATE TABLE compute_runs (
    id INTEGER PRIMARY KEY,
    workspace TEXT NOT NULL,
    command BLOB NOT NULL,
    folder BLOB NOT NULL,
    cancelled INTEGER NOT NULL,
    code INTEGER,
    duration_ms INTEGER NOT NULL,
    ended_at INTEGER NOT NULL
) STRICT;

CREATE INDEX compute_runs_key ON compute_runs (workspace, command, folder, ended_at, id);
";

/// How many completions one command and folder retain.
const KEEP: u32 = 20;

/// The key of a job's history. A digest keeps command lines out of the database.
#[derive(Debug, Clone, Copy)]
pub(super) struct Key<'a> {
    pub(super) workspace: WorkspaceId,
    pub(super) command: &'a str,
    pub(super) folder: &'a Path,
}

/// Records `run` for `key` in `store`, pruning that key in the same transaction.
/// Returns the row id used as the cutoff when reading this job's own card.
/// A Workspace whose local place is gone cannot regain history through a late completion.
///
/// # Errors
///
/// Returns a store error if the transaction fails.
pub(super) fn record(
    store: &mut Store,
    key: Key<'_>,
    run: PastRun,
) -> Result<Option<i64>, StoreError> {
    let workspace = key.workspace.to_string();
    let command = Sha256::digest(key.command.trim().as_bytes());
    let folder = key.folder.as_os_str().as_encoded_bytes();
    let cancelled = run.outcome == PastOutcome::Cancelled;
    let code = match run.outcome {
        PastOutcome::Exited { code } => code,
        PastOutcome::Cancelled => None,
    };
    store.local(|sql| {
        let inserted = sql
            .query_row(
                "INSERT INTO compute_runs (workspace, command, folder, cancelled, code, duration_ms, ended_at)
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7
                 WHERE EXISTS (SELECT 1 FROM workspace_places WHERE workspace = ?1)
                 RETURNING id",
                params![workspace, &command[..], folder, cancelled, code, run.duration_ms, run.ended_at],
                |row| row.get(0),
            )
            .optional()?;
        if inserted.is_some() {
            sql.execute(
                "DELETE FROM compute_runs WHERE workspace = ?1 AND command = ?2 AND folder = ?3
                 AND (ended_at, id) <= (SELECT ended_at, id FROM compute_runs
                                       WHERE workspace = ?1 AND command = ?2 AND folder = ?3
                                       ORDER BY ended_at DESC, id DESC LIMIT 1 OFFSET ?4)",
                params![workspace, &command[..], folder, KEEP],
            )?;
        }
        Ok(inserted)
    })
}

/// Returns retained runs for `key` in `store`, before `before` (end time, row id) if set.
///
/// # Errors
///
/// Returns a store error if the history cannot be read.
pub(super) fn read(
    store: &Store,
    key: Key<'_>,
    before: Option<(i64, i64)>,
) -> Result<JobHistory, StoreError> {
    let command = Sha256::digest(key.command.trim().as_bytes());
    let folder = key.folder.as_os_str().as_encoded_bytes();
    let (ended_at, id) = before.unzip();
    store.read(|sql| {
        let mut query = sql.prepare_cached(
            "SELECT cancelled, code, duration_ms, ended_at FROM compute_runs
             WHERE workspace = ?1 AND command = ?2 AND folder = ?3
             AND (?4 IS NULL OR (ended_at, id) < (?4, ?5))
             ORDER BY ended_at DESC, id DESC",
        )?;
        let runs = query
            .query_map(
                params![
                    key.workspace.to_string(),
                    &command[..],
                    folder,
                    ended_at,
                    id
                ],
                |row| {
                    let outcome = if row.get(0)? {
                        PastOutcome::Cancelled
                    } else {
                        PastOutcome::Exited { code: row.get(1)? }
                    };
                    Ok(PastRun {
                        outcome,
                        duration_ms: row.get(2)?,
                        ended_at: row.get(3)?,
                    })
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        let mut successful: Vec<_> = runs
            .iter()
            .filter(|run| run.outcome == (PastOutcome::Exited { code: Some(0) }))
            .map(|run| run.duration_ms)
            .collect();
        successful.sort_unstable();
        let typical_ms = successful.get(successful.len() / 2).and_then(|&upper| {
            successful
                .get((successful.len() - 1) / 2)
                .map(|&lower| i64::midpoint(lower, upper))
        });
        Ok(JobHistory {
            runs: u32::try_from(runs.len()).unwrap_or(KEEP),
            typical_ms,
            last: runs.first().copied(),
        })
    })
}

/// The history key for `job`, sharing the same relative folder across Child worktrees.
pub(super) fn key(job: &Job) -> Key<'_> {
    Key {
        workspace: job.view.workspace,
        command: &job.view.command,
        folder: &job.folder,
    }
}

/// Ends `job` in `shared` with `outcome` at `ended_at`, recording its run before notifying waiters.
/// A cancellation before the job started has no run to record.
pub(super) fn finish(shared: &Shared, job: &mut Job, outcome: PastOutcome, ended_at: i64) {
    job.group = None;
    job.ended_at = Some(ended_at);
    job.view.state = match outcome {
        PastOutcome::Cancelled => JobState::Cancelled,
        PastOutcome::Exited { code } => JobState::Exited { code },
    };
    let row = if outcome == PastOutcome::Cancelled && job.started_at.is_none() {
        shared.state.store().read(|sql| {
            let last: i64 =
                sql.query_row("SELECT COALESCE(MAX(id), 0) FROM compute_runs", [], |row| {
                    row.get(0)
                })?;
            Ok(Some(last.saturating_add(1)))
        })
    } else {
        let duration_ms = job
            .started_at
            .map_or(0, |start| ended_at.saturating_sub(start).max(0));
        let run = PastRun {
            outcome,
            duration_ms,
            ended_at,
        };
        record(&mut shared.state.store(), key(job), run)
    };
    job.history_row = row.unwrap_or_else(|error| {
        tracing::warn!(job = %job.view.id, %error, "couldn't update a queue job's history cutoff");
        None
    });
    job.ended.send_replace(Some(job.view.state));
}
