//! A stream of an Account left over from before the Machine's list of
//! Accounts couldn't be read, taken over by a new sign-in that the server
//! wouldn't let sign in as it (ADR 0097).

use std::collections::BTreeSet;

use concierge_core::{AccountChoice, AccountId, MachineId, TaskId};
use rusqlite::params;

use super::Store;
use super::copy::{self, Original};
use crate::error::StoreError;
use crate::moved_in;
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
        self.take_over_stream_noting(old, new, account, held, &[])
    }

    /// [`Store::take_over_stream`], and sets the meta pairs `note` in the
    /// same transaction, such as the daemon's reset of how much of the
    /// stream its server holds: either both happen or neither. An empty
    /// value removes the key, as in [`Store::append_with_meta`].
    ///
    /// # Errors
    ///
    /// As [`Store::take_over_stream`], and [`StoreError::Unwritable`] for a
    /// key the store keeps for itself.
    pub fn take_over_stream_noting(
        &mut self,
        old: MachineId,
        new: MachineId,
        account: AccountId,
        held: u64,
        note: &[(String, String)],
    ) -> Result<TakenOver, StoreError> {
        self.check_takeover(old, new, account)?;
        let held = i64::try_from(held).unwrap_or(i64::MAX);
        let mut streams = self.streams.clone();
        let transaction = self.connection.transaction()?;
        retire_old(&transaction, old, new, account)?;
        let unsent = unsent_above(&transaction, old, held)?;
        // The new stream starts at 1 and `copy_into` numbers in order: the
        // i-th of `unsent` becomes sequence i + 1 of `new`.
        streams.next.insert(new, 1);
        let old_sequences = sequences_of(&transaction, &unsent)?;
        let touched = copy::copy_into(
            &transaction,
            &mut streams,
            &unsent,
            new,
            copy::Copy::TakenOver,
        )?;
        carry_beside(&transaction, old, new, &old_sequences)?;
        copy::tombstone_all(&transaction, &unsent)?;
        copy::rebuild_all(&transaction, &touched)?;
        for (key, value) in note {
            super::moves::set_meta(&transaction, key, value)?;
        }
        transaction.commit()?;
        self.streams = streams::load(&self.connection)?;
        Ok(TakenOver {
            carried: unsent.len(),
            tasks: tasks_in(&touched),
        })
    }

    /// Refuses a take-over when `old` isn't the live stream of `account` or
    /// the log knows `new` already.
    fn check_takeover(
        &self,
        old: MachineId,
        new: MachineId,
        account: AccountId,
    ) -> Result<(), StoreError> {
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
        Ok(())
    }
}

/// Retires `old`, opens `new` as the stream of `account` and records `old`
/// as one of the Account's sources.
fn retire_old(
    transaction: &rusqlite::Transaction<'_>,
    old: MachineId,
    new: MachineId,
    account: AccountId,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE streams SET retired = 1 WHERE machine = ?1",
        params![key(old.uuid())],
    )?;
    streams::insert(transaction, new, Some(account))?;
    transaction.execute(
        "INSERT OR IGNORE INTO sources (machine, account) VALUES (?1, ?2)",
        params![key(old.uuid()), key(account.uuid())],
    )?;
    Ok(())
}

/// The live events of `old` above sequence `held`.
fn unsent_above(
    transaction: &rusqlite::Transaction<'_>,
    old: MachineId,
    held: i64,
) -> Result<Vec<Original>, StoreError> {
    let positions: BTreeSet<i64> = transaction
        .prepare("SELECT position FROM events WHERE machine = ?1 AND sequence > ?2")?
        .query_map(params![key(old.uuid()), held], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(copy::originals(transaction, &positions)?
        .into_iter()
        .filter(Original::is_live)
        .collect())
}

/// The Tasks among `touched`.
fn tasks_in(touched: &BTreeSet<Scope>) -> Vec<TaskId> {
    touched
        .iter()
        .filter_map(|scope| match scope {
            Scope::Task(task) => Some(TaskId::from_uuid(*task)),
            _ => None,
        })
        .collect()
}

/// The sequence each of `unsent` has in its stream, in order.
fn sequences_of(
    transaction: &rusqlite::Transaction<'_>,
    unsent: &[Original],
) -> Result<Vec<u64>, StoreError> {
    let mut select =
        transaction.prepare_cached("SELECT sequence FROM events WHERE position = ?1")?;
    unsent
        .iter()
        .map(|original| {
            let sequence: i64 = select.query_row(params![original.position], |row| row.get(0))?;
            u64::try_from(sequence).map_err(|_| StoreError::Corrupt {
                reason: format!("negative sequence number {sequence}"),
            })
        })
        .collect()
}

/// Copies what `old` kept beside each unsent event, by sequence, to the copy
/// in `new`: its sealed keys and whether a move wrote it. The key it was
/// written under `copy_into` carries already (`Copy::TakenOver`).
fn carry_beside(
    transaction: &rusqlite::Transaction<'_>,
    old: MachineId,
    new: MachineId,
    old_sequences: &[u64],
) -> Result<(), StoreError> {
    let moved_in = moved_in::runs(transaction, old)?;
    let mut copy_sealed = transaction.prepare_cached(
        "INSERT OR REPLACE INTO sealed_keys (machine, sequence, account, epoch, key)
         SELECT ?1, ?2, account, epoch, key FROM sealed_keys WHERE machine = ?3 AND sequence = ?4",
    )?;
    let mut run: Option<(u64, u64)> = None;
    for (index, old_sequence) in old_sequences.iter().enumerate() {
        let new_sequence = u64::try_from(index).unwrap_or(u64::MAX).saturating_add(1);
        let (new_key, old_key) = (key(new.uuid()), key(old.uuid()));
        let new_number = i64::try_from(new_sequence).unwrap_or(i64::MAX);
        let old_number = i64::try_from(*old_sequence).unwrap_or(i64::MAX);
        let numbers = params![new_key, new_number, old_key, old_number];
        copy_sealed.execute(numbers)?;
        if moved_in::holds(&moved_in, *old_sequence) {
            run = match run {
                Some((first, last)) if last + 1 == new_sequence => Some((first, new_sequence)),
                Some((first, last)) => {
                    moved_in::note(transaction, new, first, last)?;
                    Some((new_sequence, new_sequence))
                }
                None => Some((new_sequence, new_sequence)),
            };
        }
    }
    if let Some((first, last)) = run {
        moved_in::note(transaction, new, first, last)?;
    }
    Ok(())
}
