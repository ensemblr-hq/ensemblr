//! What the Reader says of this Machine's streams and where things live
//! (ADR 0097).

use concierge_core::{AccountChoice, AccountId, MachineId, TaskId};
use concierge_event::Replicated;

use super::Reader;
use crate::error::StoreError;
use crate::homes;
use crate::projection::key;
use crate::replication;
use crate::store::Thing;
use crate::streams;

impl Reader {
    /// The stream of This Machine only; see
    /// [`Store::machine`](crate::Store::machine).
    pub(super) fn local(&self) -> Result<MachineId, StoreError> {
        streams::local_stream(&self.connection)?.ok_or_else(|| StoreError::Corrupt {
            reason: "there is no stream of This Machine only".to_owned(),
        })
    }

    /// This Machine's live streams; see
    /// [`Store::streams`](crate::Store::streams).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn streams(&self) -> Result<Vec<(MachineId, AccountChoice)>, StoreError> {
        streams::live(&self.connection)
    }

    /// The live stream of `account`, if this Machine has one.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn stream_for(&self, account: AccountChoice) -> Result<Option<MachineId>, StoreError> {
        Ok(self
            .streams()?
            .into_iter()
            .find_map(|(machine, choice)| (choice == account).then_some(machine)))
    }

    /// Where `thing` lives; see [`Store::home`](crate::Store::home).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn home(&self, thing: &Thing) -> Result<Option<AccountChoice>, StoreError> {
        homes::of(&self.connection, thing.scope())
    }

    /// Whether the log holds `thing` other than through `account` too: a
    /// copy another Machine moved to another Account, or to This Machine
    /// only (ADR 0097). A removal from `account` then leaves it here, so its
    /// files stay.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn held_beyond(&self, thing: &Thing, account: AccountId) -> Result<bool, StoreError> {
        Ok(homes::elsewhere(&self.connection, thing.scope(), account)?.is_some())
    }

    /// Whether `account`'s Sync server removed `thing` for good, or this
    /// Machine moved it out of `account`, as far as this Machine knows: a
    /// move back brings it back there (ADR 0133).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn removed_from(&self, thing: &Thing, account: AccountId) -> Result<bool, StoreError> {
        let (kind, id) = thing.scope().indexed();
        Ok(self
            .connection
            .prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM removals WHERE account = ?1 AND kind = ?2 AND id = ?3)",
            )?
            .query_row(
                rusqlite::params![key(account.uuid()), kind, key(id)],
                |row| row.get(0),
            )?)
    }

    /// Whether the log holds a live start of `thing` that came through
    /// `account`, or `thing` is a Skill that lives there: after a move out
    /// of `account`, that means a move brought it back (ADR 0133).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn arrived_in(&self, thing: &Thing, account: AccountId) -> Result<bool, StoreError> {
        let (kind, id) = thing.scope().indexed();
        let arrived: bool = self
            .connection
            .prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM home_arrivals
                                WHERE kind = ?1 AND id = ?2 AND account = ?3)",
            )?
            .query_row(
                rusqlite::params![kind, key(id), key(account.uuid())],
                |row| row.get(0),
            )?;
        Ok(arrived || self.home(thing)? == Some(AccountChoice::Account(account)))
    }

    /// Whether `account`'s live stream holds copies a move wrote that its
    /// Sync server doesn't hold yet, when it holds the stream up to `held`
    /// (ADR 0133). A removal the server lists may be one they take back.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn moving_in(&self, account: AccountId, held: u64) -> Result<bool, StoreError> {
        let Some(stream) = self.stream_for(AccountChoice::Account(account))? else {
            return Ok(false);
        };
        let runs = crate::moved_in::runs(&self.connection, stream)?;
        Ok(runs.iter().any(|(_, last)| *last > held))
    }

    /// The Account `task`'s first message moves it to, when one was picked
    /// while its conversation hadn't started (ADR 0097). A Task in a
    /// Project goes where its Project lives instead.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn account_pick(&self, task: TaskId) -> Result<Option<AccountChoice>, StoreError> {
        homes::pick(&self.connection, task.uuid())
    }

    /// The sequence number of the last event held of `machine`, one of this
    /// Machine's streams or another Machine, 0 before the first.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn last_sequence(&self, machine: MachineId) -> Result<u64, StoreError> {
        replication::last_sequence(&self.connection, machine)
    }

    /// How many events of `account`'s live stream its Sync server doesn't
    /// hold, when it holds them up to `held`: what signing out of the
    /// Account would lose for good, since signing out deletes the stream
    /// (ADR 0097). 0 when this Machine has no live stream of `account`.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn unsent(&self, account: AccountId, held: u64) -> Result<u64, StoreError> {
        let Some(stream) = self.stream_for(AccountChoice::Account(account))? else {
            return Ok(0);
        };
        Ok(self.last_sequence(stream)?.saturating_sub(held))
    }

    /// What this Machine holds of `account`'s Machines; see
    /// [`Store::holds_for`](crate::Store::holds_for).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn holds_for(&self, account: AccountId) -> Result<Vec<(MachineId, u64)>, StoreError> {
        replication::holds_for(&self.connection, account)
    }

    /// The events of `stream` above `after`; see
    /// [`Store::stream_events_after`](crate::Store::stream_events_after).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn stream_events_after(
        &self,
        stream: MachineId,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Replicated>, StoreError> {
        replication::own_events_after(&self.connection, stream, after, max_events, max_bytes)
    }
}
