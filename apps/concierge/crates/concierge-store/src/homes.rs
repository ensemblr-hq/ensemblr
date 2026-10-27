//! Where each thing lives: in which of this Machine's Accounts, or on This
//! Machine only (ADR 0097).
//!
//! A thing lives where the stream that wrote its first event belongs: this
//! Machine's own stream of an Account (`streams`), or the Account another
//! Machine's events came through (`sources`). A Machine in neither, as every
//! other Machine is before the daemon names the Account it signed in to,
//! counts as This Machine only. `homes` follows from the log like every
//! projection, so a late event or a rebuild settles it the same way.

use concierge_core::{AccountChoice, AccountId};
use concierge_event::codec::{
    StoredAutomationEvent, StoredEvent, StoredProjectEvent, StoredSkillEvent, StoredTaskEvent,
};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::projection::key;
use crate::scope::{Scope, skill_id};

/// The Account of the stream `machine` is: one of this Machine's own, or
/// another Machine's by the Account its events came through. `None` for
/// This Machine only, and for a Machine the store knows nothing of.
pub(crate) fn writer_account(
    connection: &Connection,
    machine: Uuid,
) -> Result<Option<Uuid>, StoreError> {
    Ok(connection
        .prepare_cached(
            "SELECT coalesce((SELECT account FROM streams WHERE machine = ?1),
                             (SELECT account FROM sources WHERE machine = ?1))",
        )?
        .query_row(params![key(machine)], |row| {
            row.get::<_, Option<[u8; 16]>>(0)
        })?
        .map(Uuid::from_bytes))
}

/// Notes where the thing `event` starts lives, when `event` is its first:
/// the Account of `machine`, which wrote it. A Skill lives where it was
/// saved last, as the one changed last is the one that loads (ADR 0090).
///
/// A thing another Machine moved arrives twice: its originals through the
/// first Account, until that server removes them, and its copy through the
/// second. Both start with the same event, and nothing in them says which is
/// the copy, so the thing stays in the Account whose first event of it
/// reached this log first, at the lowest `position`, whichever order they
/// come in: a late arrival never moves it. The removal from the first
/// Account then moves it, and what this Machine wrote in the first
/// Account's stream meanwhile is copied to the second before it goes
/// ([`elsewhere`]).
pub(crate) fn note(
    transaction: &Transaction<'_>,
    position: i64,
    machine: Uuid,
    event: &StoredEvent,
) -> Result<(), StoreError> {
    let (scope, latest) = match event {
        StoredEvent::Task(StoredTaskEvent::Created { task }) => (Scope::Task(task.id), false),
        StoredEvent::Project(StoredProjectEvent::Created { project }) => {
            (Scope::Project(project.id), false)
        }
        StoredEvent::Automation(StoredAutomationEvent::Saved { automation }) => {
            (Scope::Automation(automation.id), false)
        }
        StoredEvent::Automation(StoredAutomationEvent::RunStarted { run }) => {
            (Scope::Run(run.id), false)
        }
        StoredEvent::Skill(StoredSkillEvent::Saved { name, .. }) => {
            (Scope::Skill(skill_id(name)), true)
        }
        _ => return Ok(()),
    };
    let account = writer_account(transaction, machine)?;
    let (kind, id) = scope.indexed();
    if latest {
        transaction
            .prepare_cached("INSERT OR REPLACE INTO homes (kind, id, account) VALUES (?1, ?2, ?3)")?
            .execute(params![kind, key(id), account.map(key)])?;
        return Ok(());
    }
    // Each Account's first arrival of the thing; This Machine only is x''.
    transaction
        .prepare_cached(
            "INSERT INTO home_arrivals (kind, id, account, position)
             VALUES (?1, ?2, coalesce(?3, x''), ?4)
             ON CONFLICT (kind, id, account)
             DO UPDATE SET position = min(position, excluded.position)",
        )?
        .execute(params![kind, key(id), account.map(key), position])?;
    // An Account wins over This Machine only, then the first arrival.
    transaction
        .prepare_cached(
            "INSERT OR REPLACE INTO homes (kind, id, account)
             SELECT kind, id, nullif(account, x'') FROM home_arrivals
             WHERE kind = ?1 AND id = ?2
             ORDER BY account <> x'' DESC, position LIMIT 1",
        )?
        .execute(params![kind, key(id)])?;
    Ok(())
}

/// Where else than `account` the log holds the first event of `scope`: the
/// Account it reached this log through first, or This Machine only. `None`
/// when only `account` holds it.
pub(crate) fn elsewhere(
    connection: &Connection,
    scope: Scope,
    account: AccountId,
) -> Result<Option<AccountChoice>, StoreError> {
    let (kind, id) = scope.indexed();
    Ok(connection
        .prepare_cached(
            "SELECT nullif(account, x'') FROM home_arrivals
             WHERE kind = ?1 AND id = ?2 AND account <> ?3
             ORDER BY account <> x'' DESC, position LIMIT 1",
        )?
        .query_row(params![kind, key(id), key(account.uuid())], |row| {
            row.get::<_, Option<[u8; 16]>>(0)
        })
        .optional()?
        .map(choice))
}

/// Where `scope` lives, or `None` when the log holds no first event of it.
pub(crate) fn of(
    connection: &Connection,
    scope: Scope,
) -> Result<Option<AccountChoice>, StoreError> {
    let (kind, id) = scope.indexed();
    Ok(connection
        .prepare_cached("SELECT account FROM homes WHERE kind = ?1 AND id = ?2")?
        .query_row(params![kind, key(id)], |row| {
            row.get::<_, Option<[u8; 16]>>(0)
        })
        .optional()?
        .map(choice))
}

/// Forgets where `scope` lives, and for a Task its pick, before its events
/// fold again.
pub(crate) fn clear(transaction: &Transaction<'_>, scope: Scope) -> Result<(), StoreError> {
    let (kind, id) = scope.indexed();
    transaction
        .prepare_cached("DELETE FROM homes WHERE kind = ?1 AND id = ?2")?
        .execute(params![kind, key(id)])?;
    transaction
        .prepare_cached("DELETE FROM home_arrivals WHERE kind = ?1 AND id = ?2")?
        .execute(params![kind, key(id)])?;
    if let Scope::Task(task) = scope {
        transaction
            .prepare_cached("DELETE FROM picks WHERE task = ?1")?
            .execute(params![key(task)])?;
    }
    Ok(())
}

/// Folds a pick of the Account `task` goes to with its first message:
/// only while its conversation hasn't started (ADR 0097).
pub(crate) fn picked(
    transaction: &Transaction<'_>,
    task: Uuid,
    account: Option<Uuid>,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached(
            "INSERT OR REPLACE INTO picks (task, account)
             SELECT id, ?2 FROM tasks WHERE id = ?1 AND conversation_started = 0",
        )?
        .execute(params![key(task), account.map(key)])?;
    Ok(())
}

/// The Account `task` goes to with its first message, if one was picked.
pub(crate) fn pick(
    connection: &Connection,
    task: Uuid,
) -> Result<Option<AccountChoice>, StoreError> {
    Ok(connection
        .prepare_cached("SELECT account FROM picks WHERE task = ?1")?
        .query_row(params![key(task)], |row| row.get::<_, Option<[u8; 16]>>(0))
        .optional()?
        .map(choice))
}

/// The Account a stored column names, NULL for This Machine only.
pub(crate) fn choice(account: Option<[u8; 16]>) -> AccountChoice {
    AccountChoice::from(account.map(|account| AccountId::from_uuid(Uuid::from_bytes(account))))
}
