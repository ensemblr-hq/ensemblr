//! What Machines tell each other about their logs (ADR 0073): how far each
//! Machine's events are held here, and this Machine's own events, which
//! the daemon sends to the Sync server.

use std::sync::LazyLock;

use concierge_core::{AccountId, MachineId};
use concierge_event::{Replicated, subject};
use ensemblr_log::{Subjects, Table};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::projection::key;

/// The log's table: an event's subject is its Task, in the `task` column.
pub(crate) static TABLE: LazyLock<Table> = LazyLock::new(|| {
    Table::new(Subjects::Single {
        column: "task",
        kind: subject::TASK,
    })
});

/// The highest sequence number held of each Machine's events, in Machine
/// order. The log holds each Machine's events as an unbroken run from 1, so
/// the one number says all of them (ADR 0011).
///
/// The query steps from one Machine to the next through the index instead
/// of reading every event.
pub(crate) fn holds(connection: &Connection) -> Result<Vec<(MachineId, u64)>, StoreError> {
    Ok(ensemblr_log::holds(connection)?)
}

/// The highest sequence number held of each Machine whose events came
/// through `account`, in Machine order (ADR 0097).
pub(crate) fn holds_for(
    connection: &Connection,
    account: AccountId,
) -> Result<Vec<(MachineId, u64)>, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT machine, (SELECT max(sequence) FROM events WHERE events.machine = sources.machine)
         FROM sources WHERE account = ?1 ORDER BY machine",
    )?;
    let mut rows = statement.query(params![key(account.uuid())])?;
    let mut holds = Vec::new();
    while let Some(row) = rows.next()? {
        if let Some(top) = row.get::<_, Option<i64>>(1)? {
            holds.push((
                MachineId::from_uuid(Uuid::from_bytes(row.get(0)?)),
                sequence(top)?,
            ));
        }
    }
    Ok(holds)
}

/// The highest sequence number held of `machine`'s events, 0 for none.
pub(crate) fn last_sequence(
    connection: &Connection,
    machine: MachineId,
) -> Result<u64, StoreError> {
    Ok(ensemblr_log::last_sequence(connection, machine)?)
}

/// `machine`'s events with a sequence number above `after`, in sequence
/// order: at most `max_events` (none for 0), and as many as fit in
/// `max_bytes` of payload, but always the first one if there is one.
pub(crate) fn own_events_after(
    connection: &Connection,
    machine: MachineId,
    after: u64,
    max_events: usize,
    max_bytes: usize,
) -> Result<Vec<Replicated>, StoreError> {
    TABLE
        .events_after(connection, machine, after, max_events, max_bytes)?
        .into_iter()
        .map(|event| Ok(Replicated::try_from(event)?))
        .collect()
}

fn sequence(number: i64) -> Result<u64, StoreError> {
    u64::try_from(number).map_err(|_| StoreError::Corrupt {
        reason: format!("negative sequence number {number}"),
    })
}
