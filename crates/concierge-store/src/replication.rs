//! What Machines tell each other about their logs (ADR 0073): how far each
//! Machine's events are held here, and this Machine's own events, which
//! the daemon sends to the Sync server.

use concierge_core::{AccountId, MachineId, TaskId};
use concierge_event::{EventId, Replicated};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::projection::{hlc, key};
use crate::query::sequence_to_sql;

/// The highest sequence number held of each Machine's events, in Machine
/// order. The log holds each Machine's events as an unbroken run from 1, so
/// the one number says all of them (ADR 0011).
///
/// The query steps from one Machine to the next through the index instead
/// of reading every event.
pub(crate) fn holds(connection: &Connection) -> Result<Vec<(MachineId, u64)>, StoreError> {
    let mut statement = connection.prepare_cached(
        "WITH RECURSIVE machines (machine) AS (
             SELECT min(machine) FROM events
             UNION ALL
             SELECT (SELECT min(machine) FROM events WHERE machine > machines.machine)
             FROM machines WHERE machines.machine IS NOT NULL
         )
         SELECT machine, (SELECT max(sequence) FROM events WHERE events.machine = machines.machine)
         FROM machines WHERE machine IS NOT NULL",
    )?;
    let mut rows = statement.query([])?;
    let mut holds = Vec::new();
    while let Some(row) = rows.next()? {
        holds.push((
            MachineId::from_uuid(Uuid::from_bytes(row.get(0)?)),
            sequence(row.get(1)?)?,
        ));
    }
    Ok(holds)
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
    let last: Option<i64> = connection
        .prepare_cached("SELECT max(sequence) FROM events WHERE machine = ?1")?
        .query_row(params![key(machine.uuid())], |row| row.get(0))?;
    last.map_or(Ok(0), sequence)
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
    if max_events == 0 {
        return Ok(Vec::new());
    }
    let limit = i64::try_from(max_events).unwrap_or(i64::MAX);
    let mut statement = connection.prepare_cached(
        "SELECT sequence, hlc, task, payload FROM events
         WHERE machine = ?1 AND sequence > ?2 ORDER BY sequence LIMIT ?3",
    )?;
    let mut rows = statement.query(params![key(machine.uuid()), sequence_to_sql(after), limit])?;
    let mut events = Vec::new();
    let mut bytes = 0_usize;
    while let Some(row) = rows.next()? {
        let payload: String = row.get(3)?;
        bytes = bytes.saturating_add(payload.len());
        if !events.is_empty() && bytes > max_bytes {
            break;
        }
        events.push(Replicated {
            id: EventId {
                machine,
                sequence: sequence(row.get(0)?)?,
            },
            at: hlc(row.get(1)?)?,
            task: row
                .get::<_, Option<[u8; 16]>>(2)?
                .map(|task| TaskId::from_uuid(Uuid::from_bytes(task))),
            payload,
        });
    }
    Ok(events)
}

fn sequence(number: i64) -> Result<u64, StoreError> {
    u64::try_from(number).map_err(|_| StoreError::Corrupt {
        reason: format!("negative sequence number {number}"),
    })
}
