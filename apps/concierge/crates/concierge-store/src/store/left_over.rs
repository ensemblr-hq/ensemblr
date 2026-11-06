//! A stream of an Account left over from before the Machine's list of
//! Accounts couldn't be read, taken over by a new sign-in that the server
//! wouldn't let sign in as it (ADR 0097).

use std::collections::BTreeSet;

use concierge_core::{AccountChoice, AccountId, MachineId, TaskId};
use rusqlite::params;

use super::Store;
use super::copy::{self, Original};
use crate::error::StoreError;
use crate::projection::key;
use crate::scope::Scope;
use crate::streams::{self, Known};

/// What [`Store::take_over_stream`] carried.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TakenOver {
    /// How many events went into the new stream.
    pub carried: usize,
    /// The Tasks they are in, which fold again.
    pub tasks: Vec<TaskId>,
}

impl Store {
    /// Retires `old`, the live stream of `account` a new sign-in can't take
    /// up, makes `new` the Account's stream, and carries into it what `old`
    /// wrote that the server doesn't hold, above `held`, so it goes up with
    /// the new stream. Those events become tombstones in `old`; what the
    /// server holds stays there, as any other Machine's events, and `old`
    /// counts as one of the Account's Machines from then on. One
    /// transaction.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unwritable`] when `old` isn't the live stream of
    /// `account`, or the log knows `new` already, and
    /// [`StoreError::Database`] when SQLite fails. Nothing changes then.
    pub fn take_over_stream(
        &mut self,
        old: MachineId,
        new: MachineId,
        account: AccountId,
        held: u64,
    ) -> Result<TakenOver, StoreError> {
        if self.streams.of(AccountChoice::Account(account)) != Some(old) {
            return Err(StoreError::Unwritable {
                reason: format!("{old} isn't the live stream of the Account {account}"),
            });
        }
        if streams::known(&self.connection, new)? != Known::Unknown {
            return Err(StoreError::Unwritable {
                reason: format!("the Machine id {new} is in the log already"),
            });
        }
        let held = i64::try_from(held).unwrap_or(i64::MAX);
        let mut streams = self.streams.clone();
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "UPDATE streams SET retired = 1 WHERE machine = ?1",
            params![key(old.uuid())],
        )?;
        streams::insert(&transaction, new, Some(account))?;
        transaction.execute(
            "INSERT OR IGNORE INTO sources (machine, account) VALUES (?1, ?2)",
            params![key(old.uuid()), key(account.uuid())],
        )?;
        let positions: BTreeSet<i64> = transaction
            .prepare("SELECT position FROM events WHERE machine = ?1 AND sequence > ?2")?
            .query_map(params![key(old.uuid()), held], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let unsent: Vec<Original> = copy::originals(&transaction, &positions)?
            .into_iter()
            .filter(Original::is_live)
            .collect();
        streams.next.insert(new, 1);
        let touched = copy::copy_into(&transaction, &mut streams, &unsent, new, copy::Copy::Kept)?;
        copy::tombstone_all(&transaction, &unsent)?;
        copy::rebuild_all(&transaction, &touched)?;
        transaction.commit()?;
        self.streams = streams::load(&self.connection)?;
        Ok(TakenOver {
            carried: unsent.len(),
            tasks: touched
                .iter()
                .filter_map(|scope| match scope {
                    Scope::Task(task) => Some(TaskId::from_uuid(*task)),
                    _ => None,
                })
                .collect(),
        })
    }
}
