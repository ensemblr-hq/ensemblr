//! Removing a Task for good (ADR 0079, 0095): its events become tombstones
//! and its rows in every projection go.

use rusqlite::{Transaction, params};
use uuid::Uuid;

use concierge_core::TaskId;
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
    let id = task.uuid();
    let runs = runs_started(transaction, id)?;
    // Search finds events by their position in the Task's scope, which the
    // rewrite leaves alone, but the text is what must go.
    scope::forget_search(transaction, key(id))?;
    transaction
        .prepare_cached("UPDATE events SET payload = ?2 WHERE task = ?1 AND payload <> ?2")?
        .execute(params![key(id), tombstone(task)])?;
    scope::rebuild(transaction, Scope::Task(id))?;
    for run in runs {
        scope::rebuild(transaction, Scope::Run(run))?;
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
