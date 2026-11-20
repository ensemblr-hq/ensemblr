//! Copying events into another of this Machine's streams, and turning the
//! originals into tombstones: how a Task settles into its Account with its
//! first message, and how a thing moves between Accounts (ADR 0097).

use std::collections::BTreeSet;

use concierge_core::{MachineId, TaskId};
use concierge_event::{Hlc, is_tombstone, tombstone_of};
use rusqlite::{Transaction, params};
use uuid::Uuid;

use super::insert_event;
use crate::error::StoreError;
use crate::moved_in;
use crate::projection::{hlc, readable};
use crate::scope::{self, Entry, Scope};
use crate::seal;
use crate::streams::Streams;

/// An event of the log, as a copy needs it.
#[derive(Clone)]
pub(super) struct Original {
    pub(super) position: i64,
    pub(super) machine: MachineId,
    pub(super) at: Hlc,
    pub(super) task: Option<[u8; 16]>,
    pub(super) payload: String,
    /// The key this Machine sealed it under, NULL for another Machine's
    /// event or one written before keys were noted.
    pub(super) seal: Option<String>,
}

impl Original {
    /// Whether the event is still what was written, not a tombstone.
    pub(super) fn is_live(&self) -> bool {
        !is_tombstone(&self.payload)
    }
}

/// The events at `positions`, in log order.
pub(super) fn originals(
    transaction: &Transaction<'_>,
    positions: &BTreeSet<i64>,
) -> Result<Vec<Original>, StoreError> {
    let mut select = transaction.prepare_cached(
        "SELECT position, machine, hlc, task, payload, sequence, seal FROM events
         WHERE position = ?1",
    )?;
    let mut found = Vec::with_capacity(positions.len());
    for position in positions {
        let row = select.query_row(params![position], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, [u8; 16]>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, Option<[u8; 16]>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        })?;
        found.push(row);
    }
    found.sort_by_key(|(_, machine, at, _, _, sequence, _)| (*at, *machine, *sequence));
    found
        .into_iter()
        .map(|(position, machine, at, task, payload, _, seal)| {
            Ok(Original {
                position,
                machine: MachineId::from_uuid(Uuid::from_bytes(machine)),
                at: hlc(at)?,
                task,
                payload,
                seal,
            })
        })
        .collect()
}

/// Whether a copy is part of a move into its stream, and goes to that
/// Account's server marked so (ADR 0133).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Copy {
    /// A move, or a Task settling with its first message.
    MovedIn,
    /// What this Machine wrote kept where the thing lives, before a removal
    /// takes the originals.
    Kept,
    /// What a new stream takes over from a left-over one, each under the key
    /// it was first sealed with: a removal is sealed under the epoch it ends,
    /// which the removed Collaborator still holds, and `seal` never changes
    /// once written (ADR 0098).
    TakenOver,
}

/// Writes a copy of each of `originals`, in their order, at the end of the
/// stream `to`, with its clock reading, Task and payload, and files each
/// under its scope. A copy a move writes into an Account's stream is noted
/// as moved in. Returns the scopes the copies are about.
pub(super) fn copy_into(
    transaction: &Transaction<'_>,
    streams: &mut Streams,
    originals: &[Original],
    to: MachineId,
    copy: Copy,
) -> Result<BTreeSet<Scope>, StoreError> {
    let marked = copy == Copy::MovedIn && to != streams.local;
    let mut written: Option<(u64, u64)> = None;
    let mut touched = BTreeSet::new();
    for original in originals {
        let sequence = streams.take(to)?;
        let number = i64::try_from(sequence).map_err(|_| StoreError::SequenceExhausted)?;
        let readable = readable(&original.payload);
        // A takeover keeps even a NULL seal, from before keys were noted: the
        // daemon seals that one as it always did, never under a later epoch.
        let seal = match &readable {
            _ if copy == Copy::TakenOver => original.seal.clone(),
            Some((stored, _)) => Some(seal::of(
                transaction,
                stored,
                original.task.map(Uuid::from_bytes),
            )?),
            None => Some(seal::ACCOUNT.to_owned()),
        };
        let position = insert_event(
            transaction,
            to,
            number,
            original.at,
            original.task,
            &original.payload,
            seal.as_deref(),
        )?;
        written = Some((written.map_or(sequence, |(first, _)| first), sequence));
        if let Some(scope) = readable.and_then(|(event, _)| scope::of(&event)) {
            scope::record(
                transaction,
                scope,
                Entry {
                    position,
                    at: original.at,
                    machine: to.uuid(),
                    sequence: number,
                },
            )?;
            touched.insert(scope);
        }
    }
    if let Some((first, last)) = written.filter(|_| marked) {
        moved_in::note(transaction, to, first, last)?;
    }
    Ok(touched)
}

/// Turns each of `originals` into its tombstone, keeping its Machine,
/// number and clock reading (ADR 0079).
pub(super) fn tombstone_all(
    transaction: &Transaction<'_>,
    originals: &[Original],
) -> Result<(), StoreError> {
    let mut update = transaction
        .prepare_cached("UPDATE events SET payload = ?2 WHERE position = ?1 AND payload <> ?2")?;
    for original in originals {
        let task = original
            .task
            .map(|task| TaskId::from_uuid(Uuid::from_bytes(task)));
        update.execute(params![original.position, tombstone_of(task)])?;
    }
    Ok(())
}

/// Folds each of `scopes` again from its events.
pub(super) fn rebuild_all(
    transaction: &Transaction<'_>,
    scopes: &BTreeSet<Scope>,
) -> Result<(), StoreError> {
    for scope in scopes {
        scope::rebuild(transaction, *scope)?;
    }
    Ok(())
}
