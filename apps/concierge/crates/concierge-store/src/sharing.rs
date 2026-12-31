//! Tasks shared between Accounts (ADR 0066, 0086).
//!
//! Another Account's events reach this log only for a Task it shares with
//! this Account, and `machine_accounts` says which Machines are another
//! Account's. From those events the fold takes only what belongs to the
//! Task itself: its start, its title, its Folders, who its Collaborators
//! are, what was said and done in it, and its Scratch and Claude Code
//! session. What each Account sets for itself comes from this Account's own
//! events alone: the Access level and Grants, the Approval mode, the model,
//! the thinking level and the Connectors, and how it files the Task. A Task
//! another Account started folds as Sandboxed with Ask, outside every
//! Project ([`Task::for_collaborator`](concierge_core::Task::for_collaborator)).
//!
//! Who invites and removes Collaborators, and attaches and detaches the
//! Task's Folders, is the Account that started the Task: its own such
//! events count here, and another Account's count only when that Account
//! started the Task. Where each Machine has a Folder (`FolderMapped`) stays
//! that Machine's own.

use concierge_core::{AccountId, EmailAddress, MachineId, TaskId};
use concierge_event::codec::{StoredEvent, StoredFilesEvent, StoredTask, StoredTaskEvent};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::projection::key;

/// Who shares a Task, as this Machine's log says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TaskSharing {
    /// The Account that started the Task, when it is another Account: this
    /// one was invited. `None` for this Account's own Tasks.
    pub owner: Option<SharingAccount>,
    /// Everyone the Account that started the Task invited, in the order of
    /// their latest invitation, removed ones included.
    pub collaborators: Vec<SharedWith>,
}

/// An Account, by id and email address.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SharingAccount {
    /// The Account.
    pub account: AccountId,
    /// Its email address.
    pub email: EmailAddress,
}

/// An Account invited into a Task.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SharedWith {
    /// The Account and its address.
    pub account: SharingAccount,
    /// Whether the Account that started the Task removed it since.
    pub removed: bool,
}

/// The Account another Account's `machine` is signed in to, or `None` for
/// one of this Account's own Machines.
pub(crate) fn account_of(
    connection: &Connection,
    machine: Uuid,
) -> Result<Option<Uuid>, StoreError> {
    Ok(connection
        .prepare_cached("SELECT account FROM machine_accounts WHERE machine = ?1")?
        .query_row(params![key(machine)], |row| row.get::<_, [u8; 16]>(0))
        .optional()?
        .map(Uuid::from_bytes))
}

/// Records that `machine` is `account`'s, as its events arrive.
pub(crate) fn record_machine(
    transaction: &Transaction<'_>,
    machine: MachineId,
    account: AccountId,
    email: &EmailAddress,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached(
            "INSERT INTO machine_accounts (machine, account, email) VALUES (?1, ?2, ?3)
             ON CONFLICT (machine) DO UPDATE
             SET account = excluded.account, email = excluded.email",
        )?
        .execute(params![
            key(machine.uuid()),
            key(account.uuid()),
            email.as_str()
        ])?;
    Ok(())
}

/// Whether another Account's `event` is one that belongs to the Task
/// itself, which the fold and the history take from any Account that shares
/// it. What each Account sets for itself, and anything outside the Task,
/// isn't.
pub(crate) const fn belongs_to_the_task(event: &StoredEvent) -> bool {
    match event {
        StoredEvent::Task(event) => matches!(
            event,
            StoredTaskEvent::Created { .. }
                | StoredTaskEvent::Renamed { .. }
                | StoredTaskEvent::FolderAttached { .. }
                | StoredTaskEvent::FolderModeChanged { .. }
                | StoredTaskEvent::FolderDetached { .. }
                | StoredTaskEvent::FolderMapped { .. }
                | StoredTaskEvent::HarnessChanged { .. }
                | StoredTaskEvent::SessionStarted { .. }
                | StoredTaskEvent::CollaboratorInvited { .. }
                | StoredTaskEvent::CollaboratorRemoved { .. }
        ),
        StoredEvent::Activity(_) => true,
        StoredEvent::Files(event) => matches!(
            event,
            StoredFilesEvent::ScratchStored { .. } | StoredFilesEvent::SessionStored { .. }
        ),
        StoredEvent::Project(_)
        | StoredEvent::Automation(_)
        | StoredEvent::Skill(_)
        | StoredEvent::Tombstone { .. }
        | StoredEvent::Unknown => false,
    }
}

/// Whether the fold takes `event`, recorded by `machine`.
///
/// This Account's own events all count, but for an invitation, a removal
/// or a change to the Folders in a Task another Account started. Another
/// Account's count when they belong to the Task itself
/// ([`belongs_to_the_task`]); its start only when this Machine doesn't know
/// the Task yet, which includes a start this Account's own Machines wrote
/// that the fold hasn't reached, so a Task can't be started over from
/// outside, even by an event stamped before this Account's own, and its
/// invitations, removals and changes to the Folders only when it started
/// the Task, and the thread a Codex Task runs in only for a Codex Task and
/// not when it is already another Task's, so a Collaborator can't point a
/// shared Task at a thread this Machine keeps for something else.
pub(crate) fn admits(
    transaction: &Transaction<'_>,
    machine: Uuid,
    event: &StoredEvent,
) -> Result<bool, StoreError> {
    match account_of(transaction, machine)? {
        Some(account) => admits_from(transaction, account, event),
        None => admits_own(transaction, event),
    }
}

/// Whether the fold takes this Account's own `event`: all of them, but an
/// invitation, a removal or a change to the Folders in a Task another
/// Account started.
fn admits_own(transaction: &Transaction<'_>, event: &StoredEvent) -> Result<bool, StoreError> {
    Ok(match event {
        StoredEvent::Task(event) => match owners_only(event) {
            Some(task) => owner(transaction, task)?.is_none(),
            None => true,
        },
        _ => true,
    })
}

/// Whether the fold takes `event` from another Account, `account`.
fn admits_from(
    transaction: &Transaction<'_>,
    account: Uuid,
    event: &StoredEvent,
) -> Result<bool, StoreError> {
    if !belongs_to_the_task(event) {
        return Ok(false);
    }
    Ok(match event {
        StoredEvent::Task(StoredTaskEvent::Created { task }) => !known(transaction, task.id)?,
        StoredEvent::Task(StoredTaskEvent::SessionStarted { task, session }) => {
            picks_its_session(transaction, *task)?
                && !is_another_tasks_session(transaction, *task, *session)?
        }
        StoredEvent::Task(event) => match owners_only(event) {
            Some(task) => owner(transaction, task)? == Some(account),
            None => true,
        },
        _ => true,
    })
}

/// The Task of an event only the Account that started the Task may write:
/// an invitation, a removal, a change to its Folders, or a change of its
/// Harness (ADR 0088).
const fn owners_only(event: &StoredTaskEvent) -> Option<Uuid> {
    match event {
        StoredTaskEvent::CollaboratorInvited { task, .. }
        | StoredTaskEvent::CollaboratorRemoved { task, .. }
        | StoredTaskEvent::FolderAttached { task, .. }
        | StoredTaskEvent::FolderModeChanged { task, .. }
        | StoredTaskEvent::FolderDetached { task, .. }
        | StoredTaskEvent::HarnessChanged { task, .. } => Some(*task),
        _ => None,
    }
}

/// Whether this Machine knows `task`, deleted or not: the projection holds
/// it, or the log holds its start from one of this Account's own Machines.
///
/// The log is read too because a rebuild empties the projection and folds in
/// hlc order. An event another Account stamped before this Account's own
/// start would otherwise find the Task unknown and start it over, which
/// ingest refused, so a rebuild would answer differently from ingest.
fn known(transaction: &Transaction<'_>, task: Uuid) -> Result<bool, StoreError> {
    Ok(transaction
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM tasks WHERE id = ?1)
                 OR EXISTS (SELECT 1 FROM deleted_tasks WHERE id = ?1)
                 OR EXISTS (SELECT 1 FROM events
                            WHERE task = ?1
                              AND machine NOT IN (SELECT machine FROM machine_accounts)
                              AND CASE WHEN json_valid(payload)
                                  THEN json_extract(payload, '$.group') = 'task'
                                       AND json_extract(payload, '$.kind') = 'created'
                                  ELSE 0 END)",
        )?
        .query_row(params![key(task)], |row| row.get(0))?)
}

/// Whether `task` is a Codex or Muse Code Task here. Only those two pick a
/// session for a Task after it is created (ADR 0087, ADR 0324).
fn picks_its_session(transaction: &Transaction<'_>, task: Uuid) -> Result<bool, StoreError> {
    Ok(transaction
        .prepare_cached(
            "SELECT COALESCE(json_extract(record, '$.harness'), '') IN ('codex', 'muse') FROM tasks WHERE id = ?1",
        )?
        .query_row(params![key(task)], |row| row.get::<_, bool>(0))
        .optional()?
        .unwrap_or(false))
}

/// Whether `session` is the session of a Task on this Machine other than
/// `task`, deleted or not.
fn is_another_tasks_session(
    transaction: &Transaction<'_>,
    task: Uuid,
    session: Uuid,
) -> Result<bool, StoreError> {
    Ok(transaction
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM tasks
                            WHERE id <> ?1 AND json_extract(record, '$.claude_session') = ?2)
                 OR EXISTS (SELECT 1 FROM deleted_tasks
                            WHERE id <> ?1 AND json_extract(record, '$.claude_session') = ?2)",
        )?
        .query_row(params![key(task), session.to_string()], |row| row.get(0))?)
}

/// The Account that started `task`, when it is another Account.
fn owner(transaction: &Transaction<'_>, task: Uuid) -> Result<Option<Uuid>, StoreError> {
    Ok(transaction
        .prepare_cached("SELECT owner FROM tasks WHERE id = ?1")?
        .query_row(params![key(task)], |row| row.get::<_, Option<[u8; 16]>>(0))
        .optional()?
        .flatten()
        .map(Uuid::from_bytes))
}

/// The record a Task another Account started folds to here, and that
/// Account with its address, when `machine` is another Account's.
pub(crate) fn started_elsewhere(
    transaction: &Transaction<'_>,
    machine: Uuid,
    task: &StoredTask,
) -> Result<Option<(StoredTask, Uuid, String)>, StoreError> {
    let found: Option<([u8; 16], String)> = transaction
        .prepare_cached("SELECT account, email FROM machine_accounts WHERE machine = ?1")?
        .query_row(params![key(machine)], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((account, email)) = found else {
        return Ok(None);
    };
    let theirs = task.to_task().map_err(|error| StoreError::Corrupt {
        reason: error.to_string(),
    })?;
    Ok(Some((
        StoredTask::from_task(&theirs.for_collaborator()),
        Uuid::from_bytes(account),
        email,
    )))
}

/// Marks `task` as started by `owner`, another Account.
pub(crate) fn set_owner(
    transaction: &Transaction<'_>,
    task: Uuid,
    owner: Uuid,
    email: &str,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached("UPDATE tasks SET owner = ?2, owner_email = ?3 WHERE id = ?1")?
        .execute(params![key(task), key(owner), email])?;
    Ok(())
}

/// Folds an invitation into the Task's Collaborators: a new one comes
/// last, and one invited again moves last and is no longer removed.
pub(crate) fn invite(
    transaction: &Transaction<'_>,
    task: Uuid,
    account: Uuid,
    email: &str,
    public_key: Option<&str>,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached(
            "INSERT INTO collaborators (task, account, email, removed, ordinal, public_key)
             VALUES (?1, ?2, ?3, 0,
                     (SELECT coalesce(max(ordinal), 0) + 1 FROM collaborators WHERE task = ?1),
                     ?4)
             ON CONFLICT (task, account) DO UPDATE
             SET email = excluded.email, removed = 0, ordinal = excluded.ordinal,
                 public_key = coalesce(excluded.public_key, public_key)",
        )?
        .execute(params![key(task), key(account), email, public_key])?;
    Ok(())
}

/// Folds a removal into the Task's Collaborators.
pub(crate) fn remove(
    transaction: &Transaction<'_>,
    task: Uuid,
    account: Uuid,
) -> Result<bool, StoreError> {
    let changed = transaction
        .prepare_cached(
            "UPDATE collaborators SET removed = 1
             WHERE task = ?1 AND account = ?2 AND removed = 0",
        )?
        .execute(params![key(task), key(account)])?;
    Ok(changed > 0)
}

/// Who shares `task`, as the projections hold it.
pub(crate) fn of_task(connection: &Connection, task: TaskId) -> Result<TaskSharing, StoreError> {
    let task = key(task.uuid());
    let owner: Option<(Option<[u8; 16]>, Option<String>)> = connection
        .prepare_cached("SELECT owner, owner_email FROM tasks WHERE id = ?1")?
        .query_row(params![task], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let owner = match owner {
        Some((Some(account), Some(email))) => Some(account_from(account, &email)?),
        _ => None,
    };
    let mut statement = connection.prepare_cached(
        "SELECT account, email, removed FROM collaborators WHERE task = ?1 ORDER BY ordinal",
    )?;
    let mut rows = statement.query(params![task])?;
    let mut collaborators = Vec::new();
    while let Some(row) = rows.next()? {
        collaborators.push(SharedWith {
            account: account_from(row.get(0)?, &row.get::<_, String>(1)?)?,
            removed: row.get(2)?,
        });
    }
    Ok(TaskSharing {
        owner,
        collaborators,
    })
}

/// Every other Account's Machine whose events this log holds, with that
/// Account.
pub(crate) fn other_machines(
    connection: &Connection,
) -> Result<Vec<(MachineId, SharingAccount)>, StoreError> {
    let mut statement =
        connection.prepare_cached("SELECT machine, account, email FROM machine_accounts")?;
    let mut rows = statement.query([])?;
    let mut machines = Vec::new();
    while let Some(row) = rows.next()? {
        machines.push((
            MachineId::from_uuid(Uuid::from_bytes(row.get(0)?)),
            account_from(row.get(1)?, &row.get::<_, String>(2)?)?,
        ));
    }
    Ok(machines)
}

fn account_from(account: [u8; 16], email: &str) -> Result<SharingAccount, StoreError> {
    Ok(SharingAccount {
        account: AccountId::from_uuid(Uuid::from_bytes(account)),
        email: EmailAddress::parse(email).map_err(|error| StoreError::Corrupt {
            reason: format!("the address of a shared Task's Account: {error}"),
        })?,
    })
}

/// The public key each of `task`'s Collaborators was invited with, pinned
/// by the invitation (ADR 0098), in the order they were invited; `None` for
/// one whose invitation pinned none.
pub(crate) fn pinned_keys(
    connection: &Connection,
    task: TaskId,
) -> Result<Vec<(AccountId, Option<String>)>, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT account, public_key FROM collaborators WHERE task = ?1 ORDER BY ordinal",
    )?;
    let rows = statement.query_map(params![key(task.uuid())], |row| {
        Ok((
            AccountId::from_uuid(Uuid::from_bytes(row.get(0)?)),
            row.get(1)?,
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
