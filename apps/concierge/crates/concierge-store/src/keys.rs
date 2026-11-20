//! What end-to-end encryption keeps beside the log (ADR 0098): the Task
//! keys this Machine's own invitations and removals carry sealed to other
//! Accounts, the keys of Tasks other Accounts started that were sealed to
//! this one, and the events a pull brought that can't be decrypted yet.
//!
//! None of it is an event: it never replicates, and a rebuild of the
//! projections leaves it alone. The store holds keys as the base64 text the
//! daemon hands it and does no cryptography.

use concierge_core::{AccountId, MachineId, TaskId};
use concierge_event::Replicated;
use rusqlite::{Connection, Transaction, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::projection::key;
use crate::query::sequence_to_sql;

/// A Task key sealed to another Account, as one of this Machine's own
/// invitations or removals carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedKey {
    /// The Account that can open it.
    pub account: AccountId,
    /// The epoch of the Task's key it holds.
    pub epoch: u32,
    /// The sealed key, in standard base64.
    pub key: String,
}

/// A key of a Task another Account started, opened from what that Account
/// sealed to this one. Secret.
#[derive(Clone, PartialEq, Eq)]
pub struct TaskKey {
    /// The Task.
    pub task: TaskId,
    /// The epoch of the Task's key.
    pub epoch: u32,
    /// The key, in standard base64.
    pub key: String,
}

impl std::fmt::Debug for TaskKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskKey")
            .field("task", &self.task)
            .field("epoch", &self.epoch)
            .finish_non_exhaustive()
    }
}

/// One of this Machine's own events on its way to a server, with what
/// encrypting it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// The event as the log holds it.
    pub event: Replicated,
    /// The key it is encrypted with, as the store named it when the event
    /// was written: `task:<epoch>`, `project:<id>` or `account`. `None` for
    /// an event written before the store named one.
    pub seal: Option<String>,
    /// The Task keys it carries sealed to other Accounts, if it is an
    /// invitation or a removal.
    pub sealed: Vec<SealedKey>,
    /// Whether a move copied it into this stream (ADR 0133): the server
    /// takes back a thing it removed for good when it gets one.
    pub moved_in: bool,
}

/// An event a pull brought that this Machine can't decrypt yet, kept as
/// the envelope came until its key arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEvent {
    /// Whether one of the Account's own Machines wrote it, rather than
    /// another Account's in a shared Task.
    pub own: bool,
    /// The Machine that wrote it.
    pub machine: MachineId,
    /// Its number among that Machine's events.
    pub sequence: u64,
    /// What it is about, as its envelope says, so a removal drops it.
    pub scope: Option<Uuid>,
    /// The envelope, as the daemon wrote it down.
    pub envelope: String,
}

/// Keeps `sealed` beside the event `sequence` of `machine`.
pub(crate) fn keep_sealed(
    transaction: &Transaction<'_>,
    machine: MachineId,
    sequence: i64,
    sealed: &[SealedKey],
) -> Result<(), StoreError> {
    let mut insert = transaction.prepare_cached(
        "INSERT OR REPLACE INTO sealed_keys (machine, sequence, account, epoch, key)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for one in sealed {
        insert.execute(params![
            key(machine.uuid()),
            sequence,
            key(one.account.uuid()),
            one.epoch,
            one.key
        ])?;
    }
    Ok(())
}

/// The keys the event `sequence` of `machine` carries sealed, by Account
/// and epoch.
fn sealed_of(
    connection: &Connection,
    machine: MachineId,
    sequence: u64,
) -> Result<Vec<SealedKey>, StoreError> {
    let mut select = connection.prepare_cached(
        "SELECT account, epoch, key FROM sealed_keys
         WHERE machine = ?1 AND sequence = ?2 ORDER BY account, epoch",
    )?;
    let rows = select.query_map(
        params![key(machine.uuid()), sequence_to_sql(sequence)],
        |row| {
            Ok(SealedKey {
                account: AccountId::from_uuid(Uuid::from_bytes(row.get(0)?)),
                epoch: row.get(1)?,
                key: row.get(2)?,
            })
        },
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// `machine`'s events above `after`, as
/// [`replication::own_events_after`](crate::replication::own_events_after)
/// reads them, each with its key and the keys it carries sealed.
pub(crate) fn outgoing_after(
    connection: &Connection,
    machine: MachineId,
    after: u64,
    max_events: usize,
    max_bytes: usize,
) -> Result<Vec<Outgoing>, StoreError> {
    let events =
        crate::replication::own_events_after(connection, machine, after, max_events, max_bytes)?;
    let mut seal = connection
        .prepare_cached("SELECT seal FROM events WHERE machine = ?1 AND sequence = ?2")?;
    let moved_in = crate::moved_in::runs(connection, machine)?;
    events
        .into_iter()
        .map(|event| {
            let number = sequence_to_sql(event.id.sequence);
            let seal: Option<String> =
                seal.query_row(params![key(machine.uuid()), number], |row| row.get(0))?;
            let sealed = sealed_of(connection, machine, event.id.sequence)?;
            let moved_in = crate::moved_in::holds(&moved_in, event.id.sequence);
            Ok(Outgoing {
                event,
                seal,
                sealed,
                moved_in,
            })
        })
        .collect()
}

/// Keeps `keys` as `account`'s. A key already kept stays as it is.
pub(crate) fn keep_task_keys(
    transaction: &Transaction<'_>,
    account: AccountId,
    keys: &[TaskKey],
) -> Result<(), StoreError> {
    let mut insert = transaction.prepare_cached(
        "INSERT OR IGNORE INTO task_keys (account, task, epoch, key) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for one in keys {
        insert.execute(params![
            key(account.uuid()),
            key(one.task.uuid()),
            one.epoch,
            one.key
        ])?;
    }
    Ok(())
}

/// The keys of `task` kept as `account`'s, the oldest epoch first.
pub(crate) fn task_keys(
    connection: &Connection,
    account: AccountId,
    task: TaskId,
) -> Result<Vec<TaskKey>, StoreError> {
    let mut select = connection.prepare_cached(
        "SELECT epoch, key FROM task_keys WHERE account = ?1 AND task = ?2 ORDER BY epoch",
    )?;
    let rows = select.query_map(params![key(account.uuid()), key(task.uuid())], |row| {
        Ok(TaskKey {
            task,
            epoch: row.get(0)?,
            key: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Keeps `add` as waiting for their keys in `account`, and forgets the
/// events `taken` names, which were decrypted.
pub(crate) fn update_pending(
    transaction: &Transaction<'_>,
    account: AccountId,
    add: &[PendingEvent],
    taken: &[(MachineId, u64)],
) -> Result<(), StoreError> {
    let account = key(account.uuid());
    let mut insert = transaction.prepare_cached(
        "INSERT OR IGNORE INTO pending_events (account, own, machine, sequence, scope, envelope)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for event in add {
        insert.execute(params![
            account,
            event.own,
            key(event.machine.uuid()),
            sequence_to_sql(event.sequence),
            event.scope.map(key),
            event.envelope
        ])?;
    }
    let mut delete = transaction.prepare_cached(
        "DELETE FROM pending_events WHERE account = ?1 AND machine = ?2 AND sequence = ?3",
    )?;
    for (machine, sequence) in taken {
        delete.execute(params![
            account,
            key(machine.uuid()),
            sequence_to_sql(*sequence)
        ])?;
    }
    Ok(())
}

/// The events waiting for their keys in `account`, in the order they came.
pub(crate) fn pending(
    connection: &Connection,
    account: AccountId,
) -> Result<Vec<PendingEvent>, StoreError> {
    let mut select = connection.prepare_cached(
        "SELECT own, machine, sequence, scope, envelope FROM pending_events
         WHERE account = ?1 ORDER BY id",
    )?;
    let rows = select.query_map(params![key(account.uuid())], |row| {
        Ok((
            row.get::<_, bool>(0)?,
            row.get::<_, [u8; 16]>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, Option<[u8; 16]>>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut events = Vec::new();
    for row in rows {
        let (own, machine, sequence, scope, envelope) = row?;
        events.push(PendingEvent {
            own,
            machine: MachineId::from_uuid(Uuid::from_bytes(machine)),
            sequence: u64::try_from(sequence).map_err(|_| StoreError::Corrupt {
                reason: format!("negative sequence number {sequence}"),
            })?,
            scope: scope.map(Uuid::from_bytes),
            envelope,
        });
    }
    Ok(events)
}

/// The highest number waiting for its key of each of `account`'s own
/// Machines that has one waiting.
pub(crate) fn pending_heads(
    connection: &Connection,
    account: AccountId,
) -> Result<Vec<(MachineId, u64)>, StoreError> {
    let mut select = connection.prepare_cached(
        "SELECT machine, MAX(sequence) FROM pending_events
         WHERE account = ?1 AND own = 1 GROUP BY machine ORDER BY MIN(id)",
    )?;
    let rows = select.query_map(params![key(account.uuid())], |row| {
        Ok((row.get::<_, [u8; 16]>(0)?, row.get::<_, i64>(1)?))
    })?;
    let mut heads = Vec::new();
    for row in rows {
        let (machine, sequence) = row?;
        heads.push((
            MachineId::from_uuid(Uuid::from_bytes(machine)),
            u64::try_from(sequence).map_err(|_| StoreError::Corrupt {
                reason: format!("negative sequence number {sequence}"),
            })?,
        ));
    }
    Ok(heads)
}

/// Forgets what `account` kept here, as signing out of it does: its Task
/// keys and its waiting events. The keys sealed beside events, and which
/// of them a move copied in, go with the events, by the Machines being
/// forgotten.
pub(crate) fn forget(transaction: &Transaction<'_>, account: AccountId) -> Result<(), StoreError> {
    let account = key(account.uuid());
    transaction.execute("DELETE FROM task_keys WHERE account = ?1", params![account])?;
    transaction.execute(
        "DELETE FROM pending_events WHERE account = ?1",
        params![account],
    )?;
    transaction.execute(
        "DELETE FROM sealed_keys WHERE machine IN (SELECT machine FROM forgetting)",
        [],
    )?;
    let forgotten = transaction
        .prepare_cached("SELECT machine FROM forgetting")?
        .query_map([], |row| row.get::<_, [u8; 16]>(0))?
        .map(|machine| machine.map(|machine| MachineId::from_uuid(Uuid::from_bytes(machine))))
        .collect::<Result<Vec<_>, _>>()?;
    crate::moved_in::forget(transaction, forgotten)?;
    Ok(())
}

/// Forgets the events waiting in `account` that are about `scope`, which
/// its server removed for good, as far as `through` reaches.
pub(crate) fn drop_pending_of(
    transaction: &Transaction<'_>,
    account: AccountId,
    scope: Uuid,
    through: crate::removal::Through<'_>,
) -> Result<(), StoreError> {
    let mut select = transaction.prepare_cached(
        "SELECT id, own, machine, sequence FROM pending_events WHERE account = ?1 AND scope = ?2",
    )?;
    let waiting = select
        .query_map(params![key(account.uuid()), key(scope)], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, bool>(1)?,
                row.get::<_, [u8; 16]>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut delete = transaction.prepare_cached("DELETE FROM pending_events WHERE id = ?1")?;
    // An own Machine's numbers must stay unbroken: dropping #s takes what
    // waits above it too, so the next pull fetches them again.
    let mut delete_from = transaction.prepare_cached(
        "DELETE FROM pending_events
         WHERE account = ?1 AND machine = ?2 AND own = 1 AND sequence >= ?3",
    )?;
    for (id, own, machine_bytes, sequence) in waiting {
        let machine = MachineId::from_uuid(Uuid::from_bytes(machine_bytes));
        if crate::removal::covers(through, machine, u64::try_from(sequence).unwrap_or(0)) {
            if own {
                delete_from.execute(params![key(account.uuid()), machine_bytes, sequence])?;
            }
            delete.execute(params![id])?;
        }
    }
    Ok(())
}
