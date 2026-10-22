//! Which key one of this Machine's own events is encrypted with when it goes
//! to a Sync server (ADR 0098), decided once, as the event is written.
//!
//! The store keeps no key. It names one, in `events.seal`, and the daemon
//! derives it from the Account key, or takes it from the Task keys another
//! Account sealed to this one:
//!
//! - `task:<epoch>`: an event in a Task, under the Task's key of the epoch it
//!   had when the event was written. A Task another Account started uses
//!   the newest epoch this Machine has a key of, if that is older: a
//!   removed Collaborator never gets the next one.
//! - `project:<id>`: a Project's own event, a `ProjectFileStored`, and the
//!   events of an Automation in a Project and of its Runs.
//! - `account`: everything else, Skills and Automations outside a Project
//!   among them.
//!
//! The name never changes after, so encrypting the event again, as a retried
//! push does, gives the same bytes (ADR 0073).

use rusqlite::{OptionalExtension as _, Transaction, params};
use uuid::Uuid;

use concierge_event::codec::{StoredAutomationEvent, StoredEvent};

use crate::error::StoreError;
use crate::projection::key;
use crate::scope::{self, Scope};

/// The name of the Account events key.
pub(crate) const ACCOUNT: &str = "account";

/// The key `stored`, an event of `task` if it is in one, is encrypted with,
/// as the projections stand before it is folded.
pub(crate) fn of(
    transaction: &Transaction<'_>,
    stored: &StoredEvent,
    task: Option<Uuid>,
) -> Result<String, StoreError> {
    if let Some(task) = task {
        return Ok(format!("task:{}", task_epoch(transaction, task)?));
    }
    let project = match stored {
        StoredEvent::Automation(StoredAutomationEvent::Saved { automation }) => {
            automation.project()
        }
        StoredEvent::Automation(StoredAutomationEvent::RunStarted { run }) => {
            project_of_automation(transaction, run.automation)?
        }
        _ => match scope::of(stored) {
            Some(Scope::Project(project)) => Some(project),
            Some(Scope::Automation(automation)) => project_of_automation(transaction, automation)?,
            Some(Scope::Run(run)) => project_of_run(transaction, run)?,
            _ => None,
        },
    };
    Ok(project.map_or_else(
        || ACCOUNT.to_owned(),
        |project| format!("project:{project}"),
    ))
}

/// The epoch `task`'s events are encrypted with now: its key's epoch, or
/// for a Task another Account started, the newest one this Machine holds if
/// that is older.
fn task_epoch(transaction: &Transaction<'_>, task: Uuid) -> Result<i64, StoreError> {
    let row: Option<(i64, bool)> = transaction
        .prepare_cached("SELECT epoch, owner IS NOT NULL FROM tasks WHERE id = ?1")?
        .query_row(params![key(task)], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let (epoch, theirs) = row.unwrap_or((0, false));
    if !theirs {
        return Ok(epoch);
    }
    let held: Option<i64> = transaction
        .prepare_cached("SELECT max(epoch) FROM task_keys WHERE task = ?1")?
        .query_row(params![key(task)], |row| row.get(0))?;
    Ok(held.map_or(epoch, |held| held.min(epoch)))
}

/// The Project the Automation `automation` is in, as the projections hold it.
fn project_of_automation(
    transaction: &Transaction<'_>,
    automation: Uuid,
) -> Result<Option<Uuid>, StoreError> {
    let project: Option<Option<String>> = transaction
        .prepare_cached("SELECT json_extract(record, '$.project') FROM automations WHERE id = ?1")?
        .query_row(params![key(automation)], |row| row.get(0))
        .optional()?;
    Ok(project.flatten().and_then(|text| text.parse().ok()))
}

/// The Project the Automation of the Run `run` is in.
fn project_of_run(transaction: &Transaction<'_>, run: Uuid) -> Result<Option<Uuid>, StoreError> {
    let automation: Option<[u8; 16]> = transaction
        .prepare_cached("SELECT automation FROM runs WHERE id = ?1")?
        .query_row(params![key(run)], |row| row.get(0))
        .optional()?;
    match automation {
        Some(automation) => project_of_automation(transaction, Uuid::from_bytes(automation)),
        None => Ok(None),
    }
}
