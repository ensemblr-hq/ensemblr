//! Projection record changes and search index writes.

use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;
use uuid::Uuid;

use concierge_event::Hlc;
use concierge_event::codec::{StoredOutputChange, StoredProject, StoredTask, from_json, to_json};

use crate::error::StoreError;
use crate::query::{MATCH_END, MATCH_START};

/// The bytes a UUID is stored as. Byte order matches `Uuid`'s own order.
pub(crate) fn key(id: Uuid) -> [u8; 16] {
    id.into_bytes()
}

/// Serializes the stored projection record in `value`.
pub(super) fn json<T: Serialize>(value: &T) -> Result<String, StoreError> {
    Ok(to_json(value)?)
}

/// Rewrites the record in `select`'s row through `change`. An id with no
/// row is an event about something this Machine hasn't seen created, and
/// changes nothing.
fn change_record<T: Serialize + DeserializeOwned>(
    transaction: &Transaction<'_>,
    select: &str,
    update: &str,
    id: Uuid,
    change: impl FnOnce(T) -> T,
) -> Result<Option<T>, StoreError> {
    let record: Option<String> = transaction
        .query_row(select, params![key(id)], |row| row.get(0))
        .optional()?;
    let Some(record) = record else {
        return Ok(None);
    };
    let changed = change(from_json(&record)?);
    transaction.execute(update, params![key(id), json(&changed)?])?;
    Ok(Some(changed))
}

/// Applies `change` to the Project record and updates its searchable name.
pub(super) fn change_project(
    transaction: &Transaction<'_>,
    project: Uuid,
    change: impl FnOnce(StoredProject) -> StoredProject,
) -> Result<(), StoreError> {
    let changed = change_record(
        transaction,
        "SELECT record FROM projects WHERE id = ?1",
        "UPDATE projects SET record = ?2 WHERE id = ?1",
        project,
        change,
    )?;
    if let Some(changed) = changed {
        transaction.execute(
            "UPDATE projects SET name = ?2 WHERE id = ?1",
            params![key(project), changed.name],
        )?;
    }
    Ok(())
}

/// Changes `task`'s record through `change`, which is activity in it.
pub(super) fn change_task(
    transaction: &Transaction<'_>,
    task: Uuid,
    at: Hlc,
    change: impl FnOnce(StoredTask) -> StoredTask,
) -> Result<(), StoreError> {
    rewrite_task(transaction, task, change)?;
    touch(transaction, task, at)
}

/// Changes `task`'s record through `change` without marking it active.
pub(super) fn rewrite_task(
    transaction: &Transaction<'_>,
    task: Uuid,
    change: impl FnOnce(StoredTask) -> StoredTask,
) -> Result<(), StoreError> {
    change_record(
        transaction,
        "SELECT record FROM tasks WHERE id = ?1",
        "UPDATE tasks SET record = ?2 WHERE id = ?1",
        task,
        change,
    )?;
    Ok(())
}

/// Marks `task` as active at `at`.
pub(super) fn touch(transaction: &Transaction<'_>, task: Uuid, at: Hlc) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE tasks SET last_activity = max(last_activity, ?2) WHERE id = ?1",
        params![key(task), at.to_packed()],
    )?;
    Ok(())
}

/// Sets the archived projection of `task` to `archived`.
pub(super) fn set_archived(
    transaction: &Transaction<'_>,
    task: Uuid,
    archived: bool,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE tasks SET archived = ?2 WHERE id = ?1",
        params![key(task), archived],
    )?;
    Ok(())
}

/// Puts `text` in the search index unless `task` was deleted: a message
/// another Machine wrote offline folds after the delete and mustn't be found.
/// Snippet markers in the source are replaced so an index hit cannot split them.
pub(super) fn index(
    transaction: &Transaction<'_>,
    position: i64,
    task: Uuid,
    text: &str,
) -> Result<(), StoreError> {
    let text = text.replace([MATCH_START, MATCH_END], " ");
    transaction.execute(
        "INSERT INTO search (rowid, text) SELECT ?1, ?2
         WHERE NOT EXISTS (SELECT 1 FROM deleted_tasks WHERE id = ?3)",
        params![position, text, key(task)],
    )?;
    Ok(())
}

/// Records that `machine` made or changed the file at `path` in `task`. It
/// is the Machine the file is on, until another says it changed it too.
pub(super) fn record_output(
    transaction: &Transaction<'_>,
    task: Uuid,
    path: &Path,
    change: StoredOutputChange,
    machine: Uuid,
) -> Result<(), StoreError> {
    let path = path.to_str().ok_or_else(|| StoreError::Corrupt {
        reason: format!("Output path {} isn't UTF-8", path.display()),
    })?;
    let earlier: Option<String> = transaction
        .query_row(
            "SELECT change FROM outputs WHERE task = ?1 AND path = ?2",
            params![key(task), path],
            |row| row.get(0),
        )
        .optional()?;
    let change = match earlier {
        Some(earlier) => StoredOutputChange::from_spelled(&earlier)?.then(change),
        None => change,
    };
    transaction.execute(
        "INSERT OR REPLACE INTO outputs (task, path, change, machine) VALUES (?1, ?2, ?3, ?4)",
        params![key(task), path, change.spelled(), key(machine)],
    )?;
    Ok(())
}
