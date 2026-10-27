//! What the engine keeps in phase 16's local tables (`sync::local`): its
//! marks in `sync_meta`, the envelopes it can't open yet, the epoch each
//! of this Machine's events was sealed in, and the Subjects removed for
//! good.

use std::collections::HashMap;

use ensemblr_core::{AccountId, MachineId};
use ensemblr_event::BlobHash;
use ensemblr_sync::wire::WireEvent;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::store::StoreError;

/// The `sync_meta` key of the last shared page this Machine stored.
pub(super) const SHARED_APPLIED: &str = "shared_applied";
/// The `sync_meta` key of the last removal this Machine applied.
pub(super) const REMOVED_AFTER: &str = "removed_after";

/// The `sync_meta` key of the Workspace another Account's event named the
/// blob `name` in.
pub(super) fn blob_key(name: &BlobHash) -> String {
    format!("blob/{name}")
}

/// The value `sync_meta` keeps under `key`.
pub(crate) fn meta_get(connection: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    Ok(connection
        .prepare_cached("SELECT value FROM sync_meta WHERE key = ?1")?
        .query_row([key], |row| row.get(0))
        .optional()?)
}

/// Keeps `value` under `key`.
pub(crate) fn meta_set(
    transaction: &Transaction<'_>,
    key: &str,
    value: &str,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached(
            "INSERT INTO sync_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )?
        .execute([key, value])?;
    Ok(())
}

/// The number `sync_meta` keeps under `key`.
pub(super) fn meta_number(connection: &Connection, key: &str) -> Result<Option<u64>, StoreError> {
    Ok(meta_get(connection, key)?.and_then(|value| value.parse().ok()))
}

/// An envelope that waits, with the Account that wrote it when it is
/// another's.
#[derive(Serialize, Deserialize)]
struct Waiting {
    event: WireEvent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    account: Option<AccountId>,
}

/// Keeps `envelope`, which this Machine can't open yet, for every pull to
/// try again (as Concierge's `sync/inbound.rs` does), with `account`, the
/// Account that wrote it when it is another's.
pub(super) fn wait(
    transaction: &Transaction<'_>,
    envelope: &WireEvent,
    account: Option<AccountId>,
) -> Result<(), StoreError> {
    let waiting = Waiting {
        event: envelope.clone(),
        account,
    };
    let text =
        serde_json::to_string(&waiting).map_err(|error| StoreError::Encode(error.to_string()))?;
    transaction
        .prepare_cached(
            "INSERT OR IGNORE INTO inbound_waiting (machine, sequence, envelope)
             VALUES (?1, ?2, ?3)",
        )?
        .execute(params![
            envelope.machine.to_string(),
            i64::try_from(envelope.sequence).unwrap_or(i64::MAX),
            text
        ])?;
    Ok(())
}

/// Every envelope that waits, with the Account that wrote it when it is
/// another's.
pub(super) fn waiting(
    connection: &Connection,
) -> Result<Vec<(WireEvent, Option<AccountId>)>, StoreError> {
    let mut statement = connection
        .prepare_cached("SELECT envelope FROM inbound_waiting ORDER BY machine, sequence")?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .iter()
        .filter_map(|text| serde_json::from_str::<Waiting>(text).ok())
        .map(|waiting| (waiting.event, waiting.account))
        .collect())
}

/// The highest sequence of each Machine's envelopes that wait: they count
/// as held, so a pull doesn't bring them again.
pub(super) fn waiting_heads(
    connection: &Connection,
) -> Result<HashMap<MachineId, u64>, StoreError> {
    let mut statement = connection
        .prepare_cached("SELECT machine, max(sequence) FROM inbound_waiting GROUP BY machine")?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(machine, sequence)| {
            Some((machine.parse().ok()?, u64::try_from(sequence).ok()?))
        })
        .collect())
}

/// Forgets the waiting envelope `(machine, sequence)`, which opened.
pub(super) fn unwait(
    transaction: &Transaction<'_>,
    (machine, sequence): (MachineId, u64),
) -> Result<(), StoreError> {
    transaction
        .prepare_cached("DELETE FROM inbound_waiting WHERE machine = ?1 AND sequence = ?2")?
        .execute(params![
            machine.to_string(),
            i64::try_from(sequence).unwrap_or(i64::MAX)
        ])?;
    Ok(())
}

/// The epoch this Machine's event `sequence` was sealed in, if it was.
pub(super) fn epoch_of(connection: &Connection, sequence: u64) -> Result<Option<u32>, StoreError> {
    let epoch: Option<i64> = connection
        .prepare_cached("SELECT epoch FROM event_epochs WHERE sequence = ?1")?
        .query_row([i64::try_from(sequence).unwrap_or(i64::MAX)], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(epoch.and_then(|epoch| u32::try_from(epoch).ok()))
}

/// Notes that this Machine's event `sequence` is sealed in `epoch`, for
/// good: a retry seals the same bytes (ADR 0098).
pub(super) fn set_epoch(
    transaction: &Transaction<'_>,
    sequence: u64,
    epoch: u32,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached("INSERT OR IGNORE INTO event_epochs (sequence, epoch) VALUES (?1, ?2)")?
        .execute(params![i64::try_from(sequence).unwrap_or(i64::MAX), epoch])?;
    Ok(())
}

/// Notes that the Subject `id` of `kind` was removed from the server for
/// good, at `now`.
pub(super) fn remove(
    transaction: &Transaction<'_>,
    kind: &str,
    id: &str,
    now: i64,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached(
            "INSERT OR IGNORE INTO removed_subjects (kind, id, removed_at) VALUES (?1, ?2, ?3)",
        )?
        .execute(params![kind, id, now])?;
    Ok(())
}

/// Whether the Subject `id` was removed for good, whatever its kind.
pub(super) fn is_removed(connection: &Connection, id: &str) -> Result<bool, StoreError> {
    Ok(connection
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM removed_subjects WHERE id = ?1)")?
        .query_row([id], |row| row.get(0))?)
}
