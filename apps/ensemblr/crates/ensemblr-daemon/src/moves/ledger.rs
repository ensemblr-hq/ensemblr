//! The Moves each side has seen, kept across restarts so `Status` still
//! answers (ADR 0194, §4.3): `moves_out` on the source, `moves_in` on the
//! target. Part C2 writes the tables (the store's `LOCAL_V16`); part C1 calls
//! the `out_*` functions.

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::{EnvironmentId, Lifecycle, MoveId, WorkspaceId};
use ensemblr_protocol::{MoveFailure, MoveManifest, MoveState};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// Where an arrival is, on the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InState {
    /// The package is being written, a chunk at a time.
    Receiving,
    /// `Apply` runs, or died running: what it made is in `created`.
    Applying,
    /// Everything is staged on disk; only `Commit` is left.
    Applied,
    /// The Workspace is live here.
    Committed,
    /// What was staged is gone.
    Discarded,
}

impl InState {
    const fn text(self) -> &'static str {
        match self {
            Self::Receiving => "receiving",
            Self::Applying => "applying",
            Self::Applied => "applied",
            Self::Committed => "committed",
            Self::Discarded => "discarded",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [
            Self::Receiving,
            Self::Applying,
            Self::Applied,
            Self::Committed,
            Self::Discarded,
        ]
        .into_iter()
        .find(|state| state.text() == text)
    }

    /// Whether no one has more to do with it.
    pub(super) const fn is_final(self) -> bool {
        matches!(self, Self::Committed | Self::Discarded)
    }
}

/// An arrival's row.
#[derive(Debug, Clone)]
pub(super) struct InRow {
    pub(super) manifest: MoveManifest,
    pub(super) state: InState,
    /// What `Apply` made, as JSON; empty until it begins.
    pub(super) created: String,
    /// Unix seconds of the last change.
    pub(super) at: i64,
}

const fn out_text(state: MoveState) -> &'static str {
    match state {
        MoveState::Prepared => "prepared",
        MoveState::Finished => "finished",
        MoveState::Abandoned => "abandoned",
        MoveState::Expired => "expired",
        MoveState::Reclaimed => "reclaimed",
        MoveState::Unknown => "unknown",
    }
}

fn out_parse(text: &str) -> MoveState {
    [
        MoveState::Prepared,
        MoveState::Finished,
        MoveState::Abandoned,
        MoveState::Expired,
        MoveState::Reclaimed,
    ]
    .into_iter()
    .find(|state| out_text(*state) == text)
    .unwrap_or(MoveState::Unknown)
}

/// Seconds since the Unix epoch.
pub(super) fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Logs a store failure and answers the refusal for it.
pub(super) fn store_failed(error: &StoreError) -> MoveFailure {
    tracing::error!(%error, "the Move ledger failed");
    MoveFailure::Failed {
        reason: "the store failed".to_owned(),
    }
}

/// Notes that `mv` of `workspace` to `to` began.
///
/// # Errors
///
/// `MoveFailure::Failed` when the store does.
pub(crate) fn out_started(
    shared: &Shared,
    mv: MoveId,
    workspace: WorkspaceId,
    to: EnvironmentId,
) -> Result<(), MoveFailure> {
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT OR REPLACE INTO moves_out (mv, workspace, target, state, at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    mv.to_string(),
                    workspace.to_string(),
                    to.to_string(),
                    out_text(MoveState::Prepared),
                    now()
                ],
            )?;
            Ok(())
        })
        .map_err(|error| store_failed(&error))
}

/// What the source's ledger says became of the Move `mv`, read from
/// `shared`'s store; `Unknown` for one it has no row of.
///
/// # Errors
///
/// What reading the store failed with. A target discards its arrival on
/// `Unknown`, so a read that failed must never answer it.
pub(crate) fn out_state(shared: &Shared, mv: MoveId) -> Result<MoveState, StoreError> {
    let read = shared.state.store().read(|connection| {
        Ok(connection
            .query_row(
                "SELECT state FROM moves_out WHERE mv = ?1",
                params![mv.to_string()],
                |row| row.get::<_, String>(0),
            )
            .optional()?)
    });
    Ok(read?.map_or(MoveState::Unknown, |text| out_parse(&text)))
}

/// Sets `mv`'s state inside `tx`, so it commits with the event that goes
/// with it.
///
/// # Errors
///
/// `MoveFailure::Unknown` when the ledger has no such Move,
/// `MoveFailure::Failed` when the store fails.
pub(crate) fn out_set(
    tx: &Transaction<'_>,
    mv: MoveId,
    state: MoveState,
) -> Result<(), MoveFailure> {
    let changed = tx
        .execute(
            "UPDATE moves_out SET state = ?2, at = ?3 WHERE mv = ?1",
            params![mv.to_string(), out_text(state), now()],
        )
        .map_err(|error| store_failed(&StoreError::Sql(error)))?;
    if changed == 0 {
        return Err(MoveFailure::Unknown);
    }
    Ok(())
}

/// Notes that an arrival of `manifest` began.
pub(super) fn in_started(shared: &Shared, manifest: &MoveManifest) -> Result<(), MoveFailure> {
    let json = serde_json::to_string(manifest).map_err(|error| {
        tracing::error!(%error, "couldn't write a manifest");
        MoveFailure::Failed {
            reason: "couldn't keep the manifest".to_owned(),
        }
    })?;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO moves_in (mv, workspace, source, state, manifest, created, at)
                 VALUES (?1, ?2, ?3, ?4, ?5, '', ?6)",
                params![
                    manifest.mv.to_string(),
                    manifest.workspace.to_string(),
                    manifest.from.to_string(),
                    InState::Receiving.text(),
                    json,
                    now()
                ],
            )?;
            Ok(())
        })
        .map_err(|error| store_failed(&error))
}

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<InRow>> {
    let state: String = row.get(0)?;
    let manifest: String = row.get(1)?;
    let created: String = row.get(2)?;
    let at: i64 = row.get(3)?;
    let (Some(state), Ok(manifest)) = (InState::parse(&state), serde_json::from_str(&manifest))
    else {
        tracing::warn!("skipping an unreadable arrival in the Move ledger");
        return Ok(None);
    };
    Ok(Some(InRow {
        manifest,
        state,
        created,
        at,
    }))
}

const IN_COLUMNS: &str = "state, manifest, created, at";

/// The arrival of `mv`, if the ledger has one.
pub(super) fn in_get(shared: &Shared, mv: MoveId) -> Result<Option<InRow>, MoveFailure> {
    shared
        .state
        .store()
        .read(|connection| {
            Ok(connection
                .query_row(
                    &format!("SELECT {IN_COLUMNS} FROM moves_in WHERE mv = ?1"),
                    params![mv.to_string()],
                    read_row,
                )
                .optional()?
                .flatten())
        })
        .map_err(|error| store_failed(&error))
}

/// Every arrival that isn't committed or discarded, oldest first.
pub(super) fn in_open(shared: &Shared) -> Result<Vec<InRow>, MoveFailure> {
    shared
        .state
        .store()
        .read(|connection| {
            let mut statement = connection.prepare(&format!(
                "SELECT {IN_COLUMNS} FROM moves_in
                 WHERE state NOT IN ('committed', 'discarded') ORDER BY at, mv"
            ))?;
            let rows = statement
                .query_map([], read_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows.into_iter().flatten().collect())
        })
        .map_err(|error| store_failed(&error))
}

/// The committed arrivals whose journal still owes work, oldest first. One
/// that isn't JSON is listed too, so finishing it logs why.
pub(super) fn in_unfinished(shared: &Shared) -> Result<Vec<MoveId>, MoveFailure> {
    shared
        .state
        .store()
        .read(|connection| {
            let mut statement = connection.prepare(
                "SELECT mv FROM moves_in WHERE state = 'committed' AND
                 CASE WHEN json_valid(created) THEN json_type(created, '$.finish') IS NOT NULL
                 ELSE created <> '' END ORDER BY at, mv",
            )?;
            let rows = statement
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows.iter().filter_map(|mv| mv.parse().ok()).collect())
        })
        .map_err(|error| store_failed(&error))
}

/// The committed journal of `mv` in `shared`, if it has one.
pub(super) fn in_committed_journal(
    shared: &Shared,
    mv: MoveId,
) -> Result<Option<String>, MoveFailure> {
    shared
        .state
        .store()
        .read(|connection| {
            Ok(connection
                .query_row(
                    "SELECT created FROM moves_in WHERE mv = ?1 AND state = 'committed'",
                    params![mv.to_string()],
                    |row| row.get(0),
                )
                .optional()?)
        })
        .map_err(|error| store_failed(&error))
}

/// Returns `workspace`'s decoded events from `sql` in log order, logging skipped payloads.
/// SQL read failures are returned to the caller.
pub(crate) fn workspace_events(
    sql: &Connection,
    workspace: WorkspaceId,
) -> Result<Vec<WorkspaceEvent>, StoreError> {
    let mut statement = sql.prepare("SELECT payload FROM events WHERE subject_kind = ?1 AND subject = ?2 ORDER BY hlc, machine, sequence")?;
    let payloads = statement.query_map(
        params![
            events::WORKSPACE.as_str(),
            workspace.uuid().as_bytes().as_slice()
        ],
        |row| row.get::<_, String>(0),
    )?;
    Ok(payloads
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .filter_map(|payload| {
            ensemblr_event::from_json(payload)
                .inspect_err(|error| {
                    tracing::warn!(%error, "skipping an unreadable Workspace event");
                })
                .ok()
        })
        .collect())
}

/// Reads `workspace`'s latest Arrived ID and folded lifecycle from `sql` in log order.
/// Failed SQL reads return a store error; unreadable events are logged and skipped.
pub(crate) fn latest_arrival(
    sql: &Connection,
    workspace: WorkspaceId,
) -> Result<(Option<MoveId>, Option<Lifecycle>), StoreError> {
    let read = workspace_events(sql, workspace)?;
    let latest = read.iter().rev().find_map(|event| match event {
        WorkspaceEvent::Arrived { mv, .. } => Some(*mv),
        _ => None,
    });
    let folded = read.iter().fold(None, |state, event| {
        events::fold_workspace(state, workspace, event)
    });
    Ok((latest, folded.map(|workspace| workspace.lifecycle)))
}

/// Settles only `mv`'s still-pending setup for `workspace` in `sql`.
/// Returns false before any mark is written when this completion became stale.
pub(crate) fn settle_setup(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    mv: MoveId,
) -> Result<bool, StoreError> {
    if latest_arrival(sql, workspace)? != (Some(mv), Some(Lifecycle::Live)) {
        return Ok(false);
    }
    Ok(sql.execute("UPDATE moves_in SET created = json_remove(created, '$.finish') WHERE mv = ?1 AND workspace = ?2 AND state = 'committed' AND json_extract(created, '$.finish') = 'SetupPending'", params![mv.to_string(), workspace.to_string()])? == 1)
}

/// Moves `mv` from one of `from` to `to` and stamps it, only if it is in one
/// of them: answers whether it was. The one writer of a state, so two
/// requests can't both take a step.
pub(super) fn in_advance(
    shared: &Shared,
    mv: MoveId,
    from: &[InState],
    to: InState,
) -> Result<bool, MoveFailure> {
    shared
        .state
        .store()
        .local(|sql| {
            let current: Option<String> = sql
                .query_row(
                    "SELECT state FROM moves_in WHERE mv = ?1",
                    params![mv.to_string()],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(current) = current.as_deref().and_then(InState::parse) else {
                return Ok(false);
            };
            if !from.contains(&current) {
                return Ok(false);
            }
            sql.execute(
                "UPDATE moves_in SET state = ?2, at = ?3 WHERE mv = ?1",
                params![mv.to_string(), to.text(), now()],
            )?;
            Ok(true)
        })
        .map_err(|error| store_failed(&error))
}

/// Keeps what `Apply` has made so far, as JSON, before it makes the next
/// thing.
pub(super) fn in_created(shared: &Shared, mv: MoveId, created: &str) -> Result<(), MoveFailure> {
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE moves_in SET created = ?2, at = ?3 WHERE mv = ?1",
                params![mv.to_string(), created, now()],
            )?;
            Ok(())
        })
        .map_err(|error| store_failed(&error))
}

/// Stamps `mv`: a chunk came, so the hour a stale arrival waits starts
/// over.
pub(super) fn in_touch(shared: &Shared, mv: MoveId) -> Result<(), MoveFailure> {
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE moves_in SET at = ?2 WHERE mv = ?1",
                params![mv.to_string(), now()],
            )?;
            Ok(())
        })
        .map_err(|error| store_failed(&error))
}

/// Marks `mv` committed inside `tx`, with the events and rows it commits
/// with.
pub(super) fn in_committed(
    tx: &Transaction<'_>,
    mv: MoveId,
    created: &str,
) -> Result<(), StoreError> {
    let changed = tx.execute(
        "UPDATE moves_in SET state = ?2, at = ?3, created = ?4 WHERE mv = ?1 AND state = 'applied'",
        params![mv.to_string(), InState::Committed.text(), now(), created],
    )?;
    if changed != 1 {
        return Err(rusqlite::Error::QueryReturnedNoRows.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::{EnvironmentId, MoveId, WorkspaceId};
    use ensemblr_protocol::MoveState;

    use super::*;
    use crate::store::Store;

    #[test]
    fn a_store_opened_fresh_has_both_ledgers() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("store.sqlite3");
        drop(Store::open(&path).unwrap());
        let connection = Connection::open(&path).unwrap();
        for table in ["moves_out", "moves_in"] {
            let count: i64 = connection
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "{table}");
        }
    }

    #[test]
    fn an_outgoing_move_keeps_its_state_and_a_stranger_is_unknown() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
        let mv = MoveId::from_uuid(uuid::Uuid::now_v7());
        let (workspace, to) = (
            WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
            EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
        );
        store
            .local(|sql| {
                sql.execute(
                    "INSERT INTO moves_out (mv, workspace, target, state, at) VALUES (?1, ?2, ?3, 'prepared', 1)",
                    params![mv.to_string(), workspace.to_string(), to.to_string()],
                )?;
                Ok(())
            })
            .unwrap();
        store
            .local(|sql| {
                out_set(sql, mv, MoveState::Finished).map_err(|_| StoreError::Encode("set".into()))
            })
            .unwrap();
        let read = |mv: MoveId| {
            store
                .read(|connection| {
                    Ok(connection
                        .query_row(
                            "SELECT state FROM moves_out WHERE mv = ?1",
                            [mv.to_string()],
                            |row| row.get::<_, String>(0),
                        )
                        .optional()?)
                })
                .unwrap()
        };
        assert_eq!(
            read(mv).as_deref().map(out_parse),
            Some(MoveState::Finished)
        );
        assert_eq!(read(MoveId::from_uuid(uuid::Uuid::now_v7())), None);
        assert!(
            store
                .local(|sql| out_set(
                    sql,
                    MoveId::from_uuid(uuid::Uuid::now_v7()),
                    MoveState::Finished
                )
                .map_err(|_| StoreError::Encode("unknown".into())))
                .is_err()
        );
    }

    #[test]
    fn every_in_state_round_trips_through_its_text() {
        for state in [
            InState::Receiving,
            InState::Applying,
            InState::Applied,
            InState::Committed,
            InState::Discarded,
        ] {
            assert_eq!(InState::parse(state.text()), Some(state));
        }
        assert_eq!(InState::parse("nonsense"), None);
        assert!(InState::Committed.is_final() && !InState::Applied.is_final());
    }
}

#[cfg(test)]
mod regression_tests {
    #[test]
    fn unreadable_workspace_events_do_not_block_setup() {
        let sql = rusqlite::Connection::open_in_memory().unwrap();
        sql.execute_batch("CREATE TABLE events(subject_kind TEXT, subject BLOB, payload TEXT, hlc INTEGER, machine INTEGER, sequence INTEGER)").unwrap();
        let workspace = ensemblr_core::WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        sql.execute(
            "INSERT INTO events VALUES (?1, ?2, 'invalid', 1, 1, 1)",
            rusqlite::params![
                ensemblr_core::events::WORKSPACE.as_str(),
                workspace.uuid().as_bytes().as_slice()
            ],
        )
        .unwrap();
        assert_eq!(
            super::latest_arrival(&sql, workspace).unwrap(),
            (None, None)
        );
    }
}
