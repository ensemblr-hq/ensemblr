//! What a log tells another Machine it holds, and how it decides whether it
//! lacks another Machine's event (ADR 0011, 0073). None of it reads the
//! subject columns, so it works on any app's table.

use ensemblr_base::MachineId;
use ensemblr_event::{Hlc, Recorded};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use uuid::Uuid;

use crate::error::{LogError, corrupt};
use crate::table::Continuity;

/// Whether the log lacks another Machine's `event`, checked in this order:
/// the log holds the same payload under its id, so it doesn't
/// (`Ok(false)`); it holds another payload under it, which is
/// [`LogError::ConflictingEvent`] (ADR 0073); and with
/// [`Continuity::Unbroken`] the event must be one past the highest held of
/// its Machine, counting what this transaction inserted, or it is
/// [`LogError::EventOutOfSequence`].
///
/// # Errors
///
/// The two above, [`LogError::SequenceExhausted`] past the highest number
/// there is, and [`LogError::Database`] when SQLite fails.
pub fn is_new<P: AsRef<str>>(
    transaction: &Transaction<'_>,
    event: &Recorded<P>,
    continuity: Continuity,
) -> Result<bool, LogError> {
    let id = event.id;
    let held: Option<String> = transaction
        .prepare_cached("SELECT payload FROM events WHERE machine = ?1 AND sequence = ?2")?
        .query_row(
            params![id.machine.uuid().into_bytes(), sequence_to_sql(id.sequence)],
            |row| row.get(0),
        )
        .optional()?;
    match held {
        Some(payload) if payload == event.payload.as_ref() => return Ok(false),
        Some(_) => return Err(LogError::ConflictingEvent { id }),
        None => {}
    }
    if continuity == Continuity::Unbroken {
        let expected = last_sequence(transaction, id.machine)?
            .checked_add(1)
            .ok_or(LogError::SequenceExhausted)?;
        if id.sequence != expected {
            return Err(LogError::EventOutOfSequence { id, expected });
        }
    }
    Ok(true)
}

/// The highest sequence number held of each Machine's events, in Machine
/// order. The log holds the events of a Machine whose events it is sent
/// whole as an unbroken run from 1, so one number says all of them
/// (ADR 0011).
///
/// The query steps from one Machine to the next through the index instead
/// of reading every event.
///
/// # Errors
///
/// [`LogError::Database`] when SQLite fails.
pub fn holds(connection: &Connection) -> Result<Vec<(MachineId, u64)>, LogError> {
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

/// The highest sequence number held of `machine`'s events, 0 for none.
///
/// # Errors
///
/// [`LogError::Database`] when SQLite fails.
pub fn last_sequence(connection: &Connection, machine: MachineId) -> Result<u64, LogError> {
    let last: Option<i64> = connection
        .prepare_cached("SELECT max(sequence) FROM events WHERE machine = ?1")?
        .query_row(params![machine.uuid().into_bytes()], |row| row.get(0))?;
    last.map_or(Ok(0), sequence)
}

/// The latest clock reading in the log, from any Machine, or [`Hlc::ZERO`]
/// for an empty one: where this Machine's clock goes on from.
///
/// # Errors
///
/// [`LogError::Database`] when SQLite fails, and [`LogError::Corrupt`] for
/// a reading that doesn't read back.
pub fn latest(connection: &Connection) -> Result<Hlc, LogError> {
    let latest: Option<i64> =
        connection.query_row("SELECT max(hlc) FROM events", [], |row| row.get(0))?;
    latest.map_or(Ok(Hlc::ZERO), |packed| {
        Hlc::from_packed(packed).ok_or_else(|| corrupt(format!("negative clock reading {packed}")))
    })
}

/// A stored sequence number.
pub(crate) fn sequence(number: i64) -> Result<u64, LogError> {
    u64::try_from(number).map_err(|_| corrupt(format!("negative sequence number {number}")))
}

/// `sequence` as SQLite holds it: past `i64::MAX` it is above every number
/// held.
pub(crate) fn sequence_to_sql(sequence: u64) -> i64 {
    i64::try_from(sequence).unwrap_or(i64::MAX)
}
