//! Signing a Machine in to Accounts and out of them, as the store sees it
//! (ADR 0097): a stream per Account, and an Account's events dropped when
//! the Machine leaves it.

use std::collections::BTreeSet;

use concierge_core::{AccountChoice, AccountId, MachineId, TaskId};
use rusqlite::{Transaction, params};
use uuid::Uuid;

use super::Store;
use super::scope_removal::keep_own_writes;
use crate::error::StoreError;
use crate::homes;
use crate::projection::{self, key};
use crate::removal::{self, Through};
use crate::scope::{Scope, TASK_KIND};
use crate::streams;

/// A query of the Machines of an Account, which is the statement's
/// parameter `?{parameter}`: its streams here, live or retired, and the
/// other Machines whose events came through it.
fn machines_of(parameter: u8) -> String {
    format!(
        "SELECT machine FROM streams WHERE account = ?{parameter}
         UNION SELECT machine FROM sources WHERE account = ?{parameter}"
    )
}

impl Store {
    /// Makes a stream for `account`, which the Machine just signed in to,
    /// under a Machine id no stream has had, and returns it (ADR 0097). To
    /// the Account's server the stream is an ordinary Machine.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unwritable`] when this Machine already has a live
    /// stream of `account`, and [`StoreError::Database`] when SQLite fails.
    pub fn add_stream(&mut self, account: AccountId) -> Result<MachineId, StoreError> {
        let machine = streams::fresh();
        self.add_stream_as(machine, account)?;
        Ok(machine)
    }

    /// [`Store::add_stream`] under `machine`, the Machine id the daemon
    /// signed in to `account`'s server with before it knew the Account
    /// (ADR 0097). Make it with [`MachineId::from_uuid`] of a new random
    /// UUID.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unwritable`] when this Machine already has a live
    /// stream of `account`, or the log knows `machine` already, and
    /// [`StoreError::Database`] when SQLite fails.
    pub fn add_stream_as(
        &mut self,
        machine: MachineId,
        account: AccountId,
    ) -> Result<(), StoreError> {
        self.refuse_second_stream(account)?;
        let wrote: bool = self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM events WHERE machine = ?1)",
            params![key(machine.uuid())],
            |row| row.get(0),
        )?;
        if wrote || streams::known(&self.connection, machine)? != streams::Known::Unknown {
            return Err(StoreError::Unwritable {
                reason: format!("the Machine id {machine} is in the log already"),
            });
        }
        let transaction = self.connection.transaction()?;
        streams::insert(&transaction, machine, Some(account))?;
        transaction.commit()?;
        self.streams = streams::load(&self.connection)?;
        Ok(())
    }

    /// Retires `machine`, a live stream of an Account this Machine no longer
    /// lists as signed in, such as one left over from a list of Accounts
    /// that couldn't be read, so a new sign-in to the Account gets a stream
    /// of its own (ADR 0097). Nothing of it is deleted: what it wrote still
    /// lives in its Account, and its events come back from the server like
    /// any other Machine's.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unwritable`] when `machine` isn't a live stream of an
    /// Account, and [`StoreError::Database`] when SQLite fails.
    pub fn retire_stream(&mut self, machine: MachineId) -> Result<(), StoreError> {
        let of_account =
            self.streams.live.iter().any(|(live, choice)| {
                *live == machine && *choice != AccountChoice::ThisMachineOnly
            });
        if !of_account {
            return Err(StoreError::Unwritable {
                reason: format!("{machine} isn't the live stream of an Account"),
            });
        }
        self.connection.execute(
            "UPDATE streams SET retired = 1 WHERE machine = ?1",
            params![key(machine.uuid())],
        )?;
        self.streams = streams::load(&self.connection)?;
        Ok(())
    }

    /// Gives the stream of This Machine only, `machine`, to `account`, the
    /// Account a Machine from before streams is signed in to, and makes a new
    /// stream of This Machine only, whose id it returns (ADR 0097). The
    /// Machine id the store had stays with the Account, every other Machine
    /// in the log is recorded as one that came through it, and everything
    /// in the log lives in it from then on.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unwritable`] when `machine` isn't the stream of This
    /// Machine only, this Machine already has a stream of `account`, or it
    /// has had another stream and `machine` holds events, which live on This
    /// Machine only, and
    /// [`StoreError::Database`] when SQLite fails. Nothing changes then.
    pub fn adopt_stream(
        &mut self,
        machine: MachineId,
        account: AccountId,
    ) -> Result<MachineId, StoreError> {
        if machine != self.streams.local {
            return Err(StoreError::Unwritable {
                reason: format!("{machine} isn't the stream of This Machine only"),
            });
        }
        self.refuse_second_stream(account)?;
        // A store from before streams has nothing but the stream it was
        // seeded with. In any later one, what the stream of This Machine
        // only holds lives there and must never reach a server.
        let holds_this_machine_only: bool = self.connection.query_row(
            "SELECT (SELECT count(*) FROM streams) > 1
                AND EXISTS (SELECT 1 FROM events WHERE machine = ?1)",
            params![key(machine.uuid())],
            |row| row.get(0),
        )?;
        if holds_this_machine_only {
            return Err(StoreError::Unwritable {
                reason: "this Machine has had Account streams already, so its stream of This \
                         Machine only stays its own"
                    .to_owned(),
            });
        }
        let local = streams::fresh();
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "UPDATE streams SET account = ?2 WHERE machine = ?1",
            params![key(machine.uuid()), key(account.uuid())],
        )?;
        streams::insert(&transaction, local, None)?;
        transaction.execute(
            "INSERT OR IGNORE INTO sources (machine, account)
             SELECT DISTINCT machine, ?1 FROM events
             WHERE machine NOT IN (SELECT machine FROM streams)",
            params![key(account.uuid())],
        )?;
        projection::rebuild(&transaction)?;
        transaction.commit()?;
        self.streams = streams::load(&self.connection)?;
        Ok(local)
    }

    /// Drops everything of `account`, which the Machine signs out of
    /// (ADR 0097), in one transaction: deletes every event of its streams
    /// and of every Machine whose events came through it, retires its
    /// stream for good and folds what is left. A later sign-in gets a new
    /// stream, and its pull brings the Account's events back. Returns the
    /// Tasks that are gone from the log, deleted ones included, whose files
    /// the daemon moves to the trash. A Task that moved here from the
    /// Account, and lives elsewhere now, stays.
    ///
    /// Doing it again, or for an Account this Machine never had, changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn forget_account(&mut self, account: AccountId) -> Result<Vec<TaskId>, StoreError> {
        let id = key(account.uuid());
        let mut streams = self.streams.clone();
        let transaction = self.connection.transaction()?;
        let before = tasks_in(&transaction, Some(id))?;
        let arrived = arrived_through(&transaction, id)?;
        keep_own_writes(&transaction, &mut streams, account, &arrived, None)?;
        transaction.execute(
            &format!(
                "INSERT OR IGNORE INTO forgetting (machine) {}",
                machines_of(1)
            ),
            params![id],
        )?;
        crate::keys::forget(&transaction, account)?;
        transaction.execute_batch(
            "DELETE FROM events WHERE machine IN (SELECT machine FROM forgetting);
             DELETE FROM machine_accounts WHERE machine IN (SELECT machine FROM forgetting);
             DELETE FROM forgetting;",
        )?;
        transaction.execute("DELETE FROM sources WHERE account = ?1", params![id])?;
        transaction.execute(
            "UPDATE streams SET retired = 1 WHERE account = ?1",
            params![id],
        )?;
        projection::rebuild(&transaction)?;
        let still = all_tasks(&transaction)?;
        transaction.commit()?;
        self.streams = streams::load(&self.connection)?;
        Ok(before
            .difference(&still)
            .map(|task| TaskId::from_uuid(*task))
            .collect())
    }

    /// Removes `task` from `account` for good, as that Account's Sync
    /// server did (ADR 0079, 0095, 0097): the events of `task` that the
    /// Account's Machines wrote, this Machine's stream of it included, become
    /// tombstones, and the Task folds again from what is left. The removal
    /// is recorded, so the Task can't move back into `account`. Returns
    /// whether the Task is still here, because it moved to another Account
    /// before the removal came; the daemon keeps its files then.
    ///
    /// Doing it again, or to a Task the log never held, changes nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn remove_task_from(
        &mut self,
        task: TaskId,
        account: AccountId,
    ) -> Result<bool, StoreError> {
        self.remove_task_reaching(task, account, None)
    }

    /// [`Store::remove_task_from`], for a removal the Task came back from
    /// (ADR 0133): the server took it back into `account` once each Machine
    /// had written up to its number in `through`, so only the events up to
    /// there become tombstones, and the Task stays in `account` with what
    /// came after. It isn't recorded as removed.
    ///
    /// # Errors
    ///
    /// As [`Store::remove_task_from`].
    pub fn remove_task_from_through(
        &mut self,
        task: TaskId,
        account: AccountId,
        through: &[(MachineId, u64)],
    ) -> Result<bool, StoreError> {
        self.remove_task_reaching(task, account, Some(through))
    }

    fn remove_task_reaching(
        &mut self,
        task: TaskId,
        account: AccountId,
        through: Through<'_>,
    ) -> Result<bool, StoreError> {
        let mut streams = self.streams.clone();
        let transaction = self.connection.transaction()?;
        let scopes = BTreeSet::from([Scope::Task(task.uuid())]);
        keep_own_writes(&transaction, &mut streams, account, &scopes, through)?;
        removal::remove_written_by(
            &transaction,
            task,
            &machines_of(3),
            key(account.uuid()),
            through,
        )?;
        if through.is_none() {
            record_removals(&transaction, account, [Scope::Task(task.uuid())])?;
        }
        crate::keys::drop_pending_of(&transaction, account, task.uuid(), through)?;
        let still = homes::of(&transaction, Scope::Task(task.uuid()))?.is_some();
        transaction.commit()?;
        self.streams = streams;
        Ok(still)
    }

    /// Where `thing` lives, or `None` when the log holds no start of it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn home(&self, thing: &super::Thing) -> Result<Option<AccountChoice>, StoreError> {
        homes::of(&self.connection, thing.scope())
    }

    fn refuse_second_stream(&self, account: AccountId) -> Result<(), StoreError> {
        if self.streams.of(AccountChoice::Account(account)).is_some() {
            return Err(StoreError::Unwritable {
                reason: format!("this Machine is signed in to the Account {account} already"),
            });
        }
        Ok(())
    }
}

/// Records that each of `scopes` was removed from `account` for good.
pub(super) fn record_removals(
    transaction: &Transaction<'_>,
    account: AccountId,
    scopes: impl IntoIterator<Item = Scope>,
) -> Result<(), StoreError> {
    let mut insert = transaction
        .prepare_cached("INSERT OR IGNORE INTO removals (account, kind, id) VALUES (?1, ?2, ?3)")?;
    for scope in scopes {
        let (kind, id) = scope.indexed();
        insert.execute(params![key(account.uuid()), kind, key(id)])?;
    }
    Ok(())
}

/// Whether `scope` was removed from `account` for good.
pub(super) fn was_removed(
    transaction: &Transaction<'_>,
    account: AccountId,
    scope: Scope,
) -> Result<bool, StoreError> {
    let (kind, id) = scope.indexed();
    Ok(transaction
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM removals WHERE account = ?1 AND kind = ?2 AND id = ?3)",
        )?
        .query_row(params![key(account.uuid()), kind, key(id)], |row| {
            row.get(0)
        })?)
}

/// Every thing whose first event reached this log through `account`.
fn arrived_through(
    transaction: &Transaction<'_>,
    account: [u8; 16],
) -> Result<BTreeSet<Scope>, StoreError> {
    let mut select =
        transaction.prepare_cached("SELECT kind, id FROM home_arrivals WHERE account = ?1")?;
    let rows = select.query_map(params![account], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, [u8; 16]>(1)?))
    })?;
    let mut scopes = BTreeSet::new();
    for row in rows {
        let (kind, id) = row?;
        scopes.extend(Scope::from_indexed(kind, Uuid::from_bytes(id)));
    }
    Ok(scopes)
}

/// The Tasks that live in `account`, `None` for This Machine only.
fn tasks_in(
    transaction: &Transaction<'_>,
    account: Option<[u8; 16]>,
) -> Result<BTreeSet<Uuid>, StoreError> {
    let mut select =
        transaction.prepare_cached("SELECT id FROM homes WHERE kind = ?1 AND account IS ?2")?;
    let rows = select.query_map(params![TASK_KIND, account], |row| {
        row.get::<_, [u8; 16]>(0).map(Uuid::from_bytes)
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every Task the log holds the start of.
fn all_tasks(transaction: &Transaction<'_>) -> Result<BTreeSet<Uuid>, StoreError> {
    let mut select = transaction.prepare_cached("SELECT id FROM homes WHERE kind = ?1")?;
    let rows = select.query_map(params![TASK_KIND], |row| {
        row.get::<_, [u8; 16]>(0).map(Uuid::from_bytes)
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
