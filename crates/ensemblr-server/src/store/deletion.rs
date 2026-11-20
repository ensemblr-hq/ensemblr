//! Deleting an Account, and signing a Machine out, which deletes the Account
//! when it was the last one.

use ensemblr_base::{AccountId, EmailAddress, MachineId};
use rusqlite::{OptionalExtension as _, Transaction, TransactionBehavior};

use super::published::Freed;
use super::removal::{Removal, remove};
use super::{RemovedAccount, Store, StoreError, parse_email, parse_id};
use crate::blobs::BlobFiles;

/// An Account that was deleted, and what the caller still has to do about it
/// now that the transaction has committed.
#[derive(Debug)]
pub(crate) struct Deleted {
    /// The Account's id.
    pub(crate) id: AccountId,
    /// Its address.
    pub(crate) email: EmailAddress,
    /// What went with it.
    pub(crate) removed: RemovedAccount,
    /// The Accounts whose Machines drop a Task it started when they next
    /// pull. Push them [`ensemblr_sync::wire::Push::Events`].
    pub(crate) notify: Vec<AccountId>,
    /// The blobs other Accounts held for those Tasks that nothing names any
    /// more.
    freed: Freed,
}

/// What signing a Machine out came to.
#[derive(Debug)]
pub(crate) enum SignedOut {
    /// The Machine isn't signed in (to that Account).
    NotSignedIn,
    /// The Machine is out; the Account has others.
    Machine,
    /// The Machine was the Account's last, so the Account is deleted.
    LastMachine(Deleted),
}

impl Store {
    /// Signs `machine` out if it is signed in to `account`, deleting the
    /// Account with it when no Machine is left.
    pub(crate) fn remove_machine_of(
        &self,
        account: AccountId,
        machine: MachineId,
        now: i64,
    ) -> Result<SignedOut, StoreError> {
        self.sign_out(Some(account), machine, now)
    }

    /// As [`Store::remove_machine_of`], for a Machine of whichever Account.
    pub(crate) fn remove_machine(
        &self,
        machine: MachineId,
        now: i64,
    ) -> Result<SignedOut, StoreError> {
        self.sign_out(None, machine, now)
    }

    fn sign_out(
        &self,
        account: Option<AccountId>,
        machine: MachineId,
        now: i64,
    ) -> Result<SignedOut, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let owner: Option<String> = transaction
            .query_row(
                "SELECT account FROM machines WHERE id = ?1",
                [machine.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        let Some(owner) = owner else {
            return Ok(SignedOut::NotSignedIn);
        };
        if account.is_some_and(|account| account.to_string() != owner) {
            return Ok(SignedOut::NotSignedIn);
        }
        let machines: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM machines WHERE account = ?1",
            [&owner],
            |row| row.get(0),
        )?;
        let outcome = if machines > 1 {
            transaction.execute("DELETE FROM machines WHERE id = ?1", [machine.to_string()])?;
            transaction.execute(
                "DELETE FROM share_cursors WHERE machine = ?1",
                [machine.to_string()],
            )?;
            SignedOut::Machine
        } else {
            SignedOut::LastMachine(delete(&transaction, &owner, now)?)
        };
        transaction.commit()?;
        Ok(outcome)
    }

    /// Deletes the Account at `email` with everything it started, or says
    /// there is none.
    pub(crate) fn remove_account(
        &self,
        email: &EmailAddress,
        now: i64,
    ) -> Result<Option<Deleted>, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id: Option<String> = transaction
            .query_row(
                "SELECT id FROM accounts WHERE email = ?1",
                [email.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        let Some(id) = id else {
            return Ok(None);
        };
        let deleted = delete(&transaction, &id, now)?;
        transaction.commit()?;
        Ok(Some(deleted))
    }

    /// Removes the files of a committed deletion: the blobs it freed in
    /// other Accounts and the Account's own directory.
    ///
    /// # Errors
    ///
    /// [`StoreError::Blobs`] when the Account's directory can't be removed.
    /// The rows are gone either way; removing the directory is all that is
    /// left to do.
    pub(crate) fn remove_deleted_files(
        &self,
        files: &BlobFiles,
        deleted: &Deleted,
    ) -> Result<(), StoreError> {
        self.remove_freed_files(files, &deleted.freed);
        files
            .remove_account(deleted.id)
            .map_err(|source| StoreError::Blobs {
                path: files.root().join(deleted.id.to_string()),
                source,
            })
    }
}

/// Deletes the Account `id` in `transaction`. Each Task it started that
/// another Account shares is removed for good first, so those Accounts'
/// Machines drop it at their next pull (ADR 0095); their `task_removals`
/// stay, for they belong to those Accounts. Whatever Tasks it only
/// collaborated on stay with their starters, minus its membership.
fn delete(transaction: &Transaction<'_>, id: &str, now: i64) -> Result<Deleted, StoreError> {
    let account: AccountId = parse_id(id)?;
    let email: String =
        transaction.query_row("SELECT email FROM accounts WHERE id = ?1", [id], |row| {
            row.get(0)
        })?;
    let started = {
        let mut statement =
            transaction.prepare("SELECT task FROM shared_tasks WHERE owner = ?1")?;
        statement
            .query_map([id], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut notify = std::collections::BTreeSet::new();
    let mut freed = Vec::new();
    for task in started {
        if let (
            Removal::Removed {
                freed: more,
                accounts,
            },
            _,
        ) = remove(transaction, account, parse_id(&task)?, now)?
        {
            freed.extend(more);
            notify.extend(accounts.into_iter().filter(|other| *other != account));
        }
    }
    // The Account's own guard rows go: every read of `removed_tasks` is by
    // (task, account) and its Machines can't push any more. Other Accounts'
    // guard rows stay, for their Machines may still push.
    transaction.execute("DELETE FROM removed_tasks WHERE account = ?1", [id])?;
    transaction.execute(
        "DELETE FROM share_cursors
         WHERE machine IN (SELECT id FROM machines WHERE account = ?1)",
        [id],
    )?;
    let machines = count(transaction, "machines", id)?;
    let published_copies = count(transaction, "published_copies", id)?;
    // Events, heads, blobs, run requests, turns, the Account's membership of
    // other Tasks, its removals, web sessions and Machines go with it
    // (`ON DELETE CASCADE`).
    transaction.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
    transaction.execute("DELETE FROM codes WHERE email = ?1", [&email])?;
    Ok(Deleted {
        id: account,
        email: parse_email(&email)?,
        removed: RemovedAccount {
            machines,
            published_copies,
        },
        notify: notify.into_iter().collect(),
        freed,
    })
}

/// How many rows of `table` belong to the Account `id`.
fn count(transaction: &Transaction<'_>, table: &str, id: &str) -> Result<u64, StoreError> {
    let rows: i64 = transaction.query_row(
        &format!("SELECT COUNT(*) FROM {table} WHERE account = ?1"),
        [id],
        |row| row.get(0),
    )?;
    Ok(u64::try_from(rows).unwrap_or(u64::MAX))
}
