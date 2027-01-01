//! This Machine's own streams of events: one per Account it signed in to,
//! and one for This Machine only (ADR 0097). Each is numbered 1, 2, 3
//! without gaps under a Machine id of its own (ADR 0011), so to its server a
//! stream is an ordinary Machine.

use std::collections::{HashMap, HashSet};

use concierge_core::{AccountChoice, AccountId, MachineId};
use rusqlite::{Connection, OptionalExtension as _, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::homes::choice;
use crate::projection::key;

/// The live streams and the number each one's next event gets.
#[derive(Debug, Clone)]
pub(crate) struct Streams {
    /// The stream of This Machine only.
    pub(crate) local: MachineId,
    /// Every live stream with where it belongs, by Machine id.
    pub(crate) live: Vec<(MachineId, AccountChoice)>,
    /// The sequence number each live stream's next event gets.
    pub(crate) next: HashMap<MachineId, u64>,
}

impl Streams {
    /// The live stream of `account`, if this Machine has one.
    pub(crate) fn of(&self, account: AccountChoice) -> Option<MachineId> {
        self.live
            .iter()
            .find_map(|(machine, choice)| (*choice == account).then_some(*machine))
    }

    /// Takes the next sequence number of `stream`.
    pub(crate) fn take(&mut self, stream: MachineId) -> Result<u64, StoreError> {
        let next = self.next.entry(stream).or_insert(1);
        let sequence = *next;
        *next = sequence
            .checked_add(1)
            .ok_or(StoreError::SequenceExhausted)?;
        Ok(sequence)
    }
}

/// Makes sure there is a live stream of This Machine only: `legacy`, the id
/// the store had before it had streams, when no stream has it yet, or a new
/// one.
pub(crate) fn ensure_local(connection: &Connection, legacy: MachineId) -> Result<(), StoreError> {
    if local_stream(connection)?.is_some() {
        return Ok(());
    }
    let known: bool = connection
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM streams WHERE machine = ?1)")?
        .query_row(params![key(legacy.uuid())], |row| row.get(0))?;
    let machine = if known { fresh() } else { legacy };
    insert(connection, machine, None)
}

/// The live stream of This Machine only, if there is one.
pub(crate) fn local_stream(connection: &Connection) -> Result<Option<MachineId>, StoreError> {
    Ok(connection
        .prepare_cached("SELECT machine FROM streams WHERE account IS NULL AND retired = 0")?
        .query_row([], |row| row.get::<_, [u8; 16]>(0))
        .optional()?
        .map(machine_id))
}

/// Every live stream, by Machine id, with where it belongs.
pub(crate) fn live(connection: &Connection) -> Result<Vec<(MachineId, AccountChoice)>, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT machine, account FROM streams WHERE retired = 0 ORDER BY machine",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            machine_id(row.get(0)?),
            choice(row.get::<_, Option<[u8; 16]>>(1)?),
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every stream this Machine has or had, by Machine id, the ones it signed out
/// of included.
pub(crate) fn own(connection: &Connection) -> Result<HashSet<MachineId>, StoreError> {
    let mut statement = connection.prepare_cached("SELECT machine FROM streams")?;
    let rows = statement.query_map([], |row| Ok(machine_id(row.get(0)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Reads the live streams and their counters.
pub(crate) fn load(connection: &Connection) -> Result<Streams, StoreError> {
    let local = local_stream(connection)?.ok_or_else(|| StoreError::Corrupt {
        reason: "there is no stream of This Machine only".to_owned(),
    })?;
    let live = live(connection)?;
    let mut next = HashMap::new();
    for (machine, _) in &live {
        let top = crate::replication::last_sequence(connection, *machine)?;
        next.insert(
            *machine,
            top.checked_add(1).ok_or(StoreError::SequenceExhausted)?,
        );
    }
    Ok(Streams { local, live, next })
}

/// Records `machine` as a live stream of `account`, `None` for This
/// Machine only.
pub(crate) fn insert(
    connection: &Connection,
    machine: MachineId,
    account: Option<AccountId>,
) -> Result<(), StoreError> {
    connection
        .prepare_cached("INSERT INTO streams (machine, account) VALUES (?1, ?2)")?
        .execute(params![
            key(machine.uuid()),
            account.map(|account| key(account.uuid()))
        ])?;
    Ok(())
}

/// What the store knows of `machine`: whether it is one of this Machine's
/// streams, live or not, with its Account, and else the Account its events
/// came through, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Known {
    /// One of this Machine's live streams.
    Live,
    /// A stream this Machine signed out of, which was of this Account.
    Retired(Option<Uuid>),
    /// Another Machine, whose events came through this Account.
    Source(Uuid),
    /// Nothing.
    Unknown,
}

/// What the store knows of `machine`.
pub(crate) fn known(connection: &Connection, machine: MachineId) -> Result<Known, StoreError> {
    let stream: Option<(Option<[u8; 16]>, bool)> = connection
        .prepare_cached("SELECT account, retired FROM streams WHERE machine = ?1")?
        .query_row(params![key(machine.uuid())], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    if let Some((account, retired)) = stream {
        return Ok(if retired {
            Known::Retired(account.map(Uuid::from_bytes))
        } else {
            Known::Live
        });
    }
    let source: Option<[u8; 16]> = connection
        .prepare_cached("SELECT account FROM sources WHERE machine = ?1")?
        .query_row(params![key(machine.uuid())], |row| row.get(0))
        .optional()?;
    Ok(source.map_or(Known::Unknown, |account| {
        Known::Source(Uuid::from_bytes(account))
    }))
}

/// A Machine id no stream has had.
pub(crate) fn fresh() -> MachineId {
    MachineId::from_uuid(Uuid::new_v4())
}

fn machine_id(bytes: [u8; 16]) -> MachineId {
    MachineId::from_uuid(Uuid::from_bytes(bytes))
}
