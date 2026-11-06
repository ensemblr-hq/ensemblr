//! Removing a Task for good (ADR 0079, 0095): its events become tombstones
//! and its rows in every projection go.

use std::collections::BTreeSet;

use rusqlite::{Transaction, params};
use uuid::Uuid;

use concierge_core::{MachineId, TaskId};
use concierge_event::codec::{StoredAutomationEvent, StoredEvent};
use concierge_event::tombstone;

use crate::error::StoreError;
use crate::projection::{key, readable};
use crate::scope::{self, Scope};

/// Replaces the payload of every event of `task` with its tombstone, keeping
/// each event's Machine, number and clock reading, and empties the rows the
/// Task and the Runs it started have in the projections. Doing it again, or
/// to a Task the log never held, changes nothing.
pub(crate) fn remove(transaction: &Transaction<'_>, task: TaskId) -> Result<(), StoreError> {
    tombstone_events(transaction, task, None, None)
}

/// How far a removal reaches, as a Sync server says (ADR 0133): the
/// events up to each Machine's number here, or with `None` every one.
pub(crate) type Through<'a> = Option<&'a [(MachineId, u64)]>;

/// Whether a removal that reaches `through` takes the event `sequence` of
/// `machine`: every event when it reaches all of them, else one up to its
/// Machine's number. A Machine it doesn't name wrote none of them.
pub(crate) fn covers(through: Through<'_>, machine: MachineId, sequence: u64) -> bool {
    through.is_none_or(|through| {
        through
            .iter()
            .any(|(bounded, top)| *bounded == machine && sequence <= *top)
    })
}

/// The positions among `positions` whose events a removal that reaches
/// `through` takes.
pub(crate) fn within(
    transaction: &Transaction<'_>,
    positions: BTreeSet<i64>,
    through: Through<'_>,
) -> Result<BTreeSet<i64>, StoreError> {
    if through.is_none() {
        return Ok(positions);
    }
    let mut select =
        transaction.prepare_cached("SELECT machine, sequence FROM events WHERE position = ?1")?;
    let mut kept = BTreeSet::new();
    for position in positions {
        let (machine, sequence) = select.query_row(params![position], |row| {
            Ok((row.get::<_, [u8; 16]>(0)?, row.get::<_, i64>(1)?))
        })?;
        let machine = MachineId::from_uuid(Uuid::from_bytes(machine));
        if covers(through, machine, u64::try_from(sequence).unwrap_or(0)) {
            kept.insert(position);
        }
    }
    Ok(kept)
}

/// [`remove`], for the events of `task` that the Machines `machines`
/// selects wrote, as far as `through` reaches: `machines` is a query of
/// one column that takes `account` as `?3`. The Task and its Runs fold
/// again from the events left, so a copy of it that moved to another
/// Account stays (ADR 0097), and so does one that came back (ADR 0133).
pub(crate) fn remove_written_by(
    transaction: &Transaction<'_>,
    task: TaskId,
    machines: &str,
    account: [u8; 16],
    through: Through<'_>,
) -> Result<(), StoreError> {
    tombstone_events(transaction, task, Some((machines, account)), through)
}

fn tombstone_events(
    transaction: &Transaction<'_>,
    task: TaskId,
    written_by: Option<(&str, [u8; 16])>,
    through: Through<'_>,
) -> Result<(), StoreError> {
    let id = task.uuid();
    let runs = runs_started(transaction, id)?;
    // Search finds events by their position in the Task's scope, which the
    // rewrite leaves alone, but the text is what must go.
    scope::forget_search(transaction, key(id))?;
    match (written_by, through) {
        (None, _) => {
            transaction
                .prepare_cached("UPDATE events SET payload = ?2 WHERE task = ?1 AND payload <> ?2")?
                .execute(params![key(id), tombstone(task)])?;
        }
        (Some((machines, account)), None) => {
            transaction
                .prepare_cached(&format!(
                    "UPDATE events SET payload = ?2
                     WHERE task = ?1 AND payload <> ?2 AND machine IN ({machines})"
                ))?
                .execute(params![key(id), tombstone(task), account])?;
        }
        (Some(written_by), Some(_)) => tombstone_within(transaction, task, written_by, through)?,
    }
    scope::rebuild(transaction, Scope::Task(id))?;
    for run in runs {
        scope::rebuild(transaction, Scope::Run(run))?;
    }
    Ok(())
}

/// Turns the events of `task` that the Machines `machines` selects wrote
/// into tombstones, as far as `through` reaches.
fn tombstone_within(
    transaction: &Transaction<'_>,
    task: TaskId,
    (machines, account): (&str, [u8; 16]),
    through: Through<'_>,
) -> Result<(), StoreError> {
    let mut select = transaction.prepare_cached(&format!(
        "SELECT position FROM events
         WHERE task = ?1 AND payload <> ?2 AND machine IN ({machines})"
    ))?;
    let positions = select
        .query_map(params![key(task.uuid()), tombstone(task), account], |row| {
            row.get(0)
        })?
        .collect::<Result<BTreeSet<i64>, _>>()?;
    let mut update =
        transaction.prepare_cached("UPDATE events SET payload = ?2 WHERE position = ?1")?;
    for position in within(transaction, positions, through)? {
        update.execute(params![position, tombstone(task)])?;
    }
    Ok(())
}

/// The Runs the events of `task` start: each is a Run of its own scope,
/// whose row follows from its start alone.
fn runs_started(transaction: &Transaction<'_>, task: Uuid) -> Result<Vec<Uuid>, StoreError> {
    let mut select = transaction.prepare_cached("SELECT payload FROM events WHERE task = ?1")?;
    let mut rows = select.query(params![key(task)])?;
    let mut runs = Vec::new();
    while let Some(row) = rows.next()? {
        if let Some((StoredEvent::Automation(StoredAutomationEvent::RunStarted { run }), _)) =
            readable(&row.get::<_, String>(0)?)
        {
            runs.push(run.id);
        }
    }
    Ok(runs)
}
