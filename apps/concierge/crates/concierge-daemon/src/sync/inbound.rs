//! Opening what a pull brought (ADR 0098): the Task keys sealed to this
//! Account, then every event that opens, with the events still waiting
//! for their keys from earlier pulls first.
//!
//! An event that doesn't open is never taken in. It waits in the store as
//! its envelope came, and every later pull tries it again, so an event of a
//! shared Task that arrives before the invitation carrying its key, in an
//! earlier page, opens once the invitation is here. A pull says this Machine
//! holds the Account's own events that wait, so the server sends what
//! follows; and their Machine's later events wait behind them, since the
//! store takes each Machine's events in order. Another Account's events
//! wait on their own, and the pull still says how far it stored them
//! (`shared_applied`): the server moves its cursors for every shared Task at
//! once, so holding that back would bring the same page again and again.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use concierge_core::{AccountId, MachineId};
use concierge_event::Replicated;
use concierge_store::{PendingEvent, Reader, SharedEvent, StoreError, TaskKey};
use ensemblr_crypto::PublicKey;
use ensemblr_sync::wire::{SharedEvent as WireShared, WireEvent};

use super::envelope::{self, Keyring, Unreadable};
use crate::account::AccountKeys;

/// What a page comes to.
#[derive(Debug, Default)]
pub(super) struct Opened {
    /// The Task keys sealed to this Account, for the store to keep.
    pub(super) keys: Vec<TaskKey>,
    /// The Account's own events that opened, each Machine's in order.
    pub(super) own: Vec<Replicated>,
    /// Other Accounts' events that opened.
    pub(super) shared: Vec<SharedEvent>,
    /// The events still waiting for their keys.
    pub(super) waiting: Vec<PendingEvent>,
    /// The events that waited before and opened now.
    pub(super) taken: Vec<(MachineId, u64)>,
}

/// Opens `own` and `shared`, a page from `account`'s server, with the
/// events waiting from earlier pulls before them.
///
/// # Errors
///
/// [`Unreadable`] for an event no Machine could have written, and
/// [`StoreError`] when the store can't be read.
pub(super) fn open_page(
    reader: &Reader,
    account: AccountId,
    keys: &AccountKeys,
    senders: HashMap<AccountId, PublicKey>,
    own: Vec<WireEvent>,
    shared: Vec<WireShared>,
) -> Result<Result<Opened, Unreadable>, StoreError> {
    for wire in own.iter().chain(shared.iter().map(|shared| &shared.event)) {
        if let Err(unreadable) = envelope::check_clock(wire) {
            return Ok(Err(unreadable));
        }
    }
    let (waited_own, waited_shared) = waited(reader, account)?;
    let senders = with_pinned(reader, account, senders, &waited_shared)?;
    let mut keyring = Keyring::new(reader, account, keys).trusting(senders);
    // Only another Account seals this one keys, so only its events carry
    // them; those waiting count too, since an invitation that came before
    // its Task's start waits for it (ADR 0098).
    let sealers = waited_shared
        .iter()
        .chain(&shared)
        .map(|shared| (&shared.event, shared.account));
    let mut opened = Opened {
        keys: keyring.open_sealed(sealers)?,
        ..Opened::default()
    };
    let waited_ids: HashSet<(MachineId, u64)> = waited_own
        .iter()
        .chain(waited_shared.iter().map(|shared| &shared.event))
        .map(envelope::id_of)
        .collect();
    open_own(
        &keyring,
        &waited_ids,
        waited_own.into_iter().chain(own),
        &mut opened,
    )?;
    open_shared(
        &keyring,
        &waited_ids,
        waited_shared.into_iter().chain(shared),
        &mut opened,
    )?;
    if !opened.waiting.is_empty() {
        tracing::info!(%account, waiting = opened.waiting.len(), "kept events whose keys haven't arrived");
    }
    Ok(Ok(opened))
}

/// Opens the Account's own events, each Machine's in order: once one of a
/// Machine's events waits, so does every later one of it.
fn open_own(
    keyring: &Keyring<'_>,
    waited: &HashSet<(MachineId, u64)>,
    events: impl Iterator<Item = WireEvent>,
    opened: &mut Opened,
) -> Result<(), StoreError> {
    let mut blocked: HashSet<MachineId> = HashSet::new();
    for wire in events {
        let id = envelope::id_of(&wire);
        let event = if blocked.contains(&wire.machine) {
            None
        } else {
            keyring.open(&wire)?
        };
        if let Some(event) = event {
            if waited.contains(&id) {
                opened.taken.push(id);
            }
            opened.own.push(event);
        } else {
            blocked.insert(wire.machine);
            if !waited.contains(&id) {
                opened
                    .waiting
                    .push(waiting(true, &wire, &serialized(&wire)));
            }
        }
    }
    Ok(())
}

/// Opens other Accounts' events, each on its own. The server sends a shared
/// Task's events again until it knows this Machine stored its invitation,
/// so one may wait and come again.
fn open_shared(
    keyring: &Keyring<'_>,
    waited: &HashSet<(MachineId, u64)>,
    events: impl Iterator<Item = WireShared>,
    opened: &mut Opened,
) -> Result<(), StoreError> {
    let mut seen: HashSet<(MachineId, u64)> = HashSet::new();
    for shared in events {
        let id = envelope::id_of(&shared.event);
        if !seen.insert(id) {
            continue;
        }
        match keyring.open(&shared.event)? {
            Some(event) => {
                if waited.contains(&id) {
                    opened.taken.push(id);
                }
                opened
                    .shared
                    .push(SharedEvent::new(event, shared.account, shared.email));
            }
            None if !waited.contains(&id) => {
                opened
                    .waiting
                    .push(waiting(false, &shared.event, &serialized(&shared)));
            }
            None => {}
        }
    }
    Ok(())
}

/// `senders`, with the key this Machine pinned for each other Account
/// whose waiting event seals `account` a Task key and that `senders` lacks:
/// the page that brought the event pinned it ([`fingerprints`]).
///
/// [`fingerprints`]: super::fingerprints
fn with_pinned(
    reader: &Reader,
    account: AccountId,
    mut senders: HashMap<AccountId, PublicKey>,
    waited: &[WireShared],
) -> Result<HashMap<AccountId, PublicKey>, StoreError> {
    for shared in waited {
        let seals_this = shared
            .event
            .sealed
            .iter()
            .any(|sealed| sealed.account == account);
        if !seals_this || senders.contains_key(&shared.account) {
            continue;
        }
        let name = super::account_key(super::fingerprints::PINNED_KEY, shared.account);
        if let Some(public) = reader
            .meta(&name)?
            .and_then(|text| PublicKey::from_base64(&text).ok())
        {
            senders.insert(shared.account, public);
        }
    }
    Ok(senders)
}

/// The events of `account` waiting for their keys, the Account's own and
/// other Accounts', in the order they came. One that no longer reads is
/// left out with a warning; the server holds it all the same.
pub(super) fn waited(
    reader: &Reader,
    account: AccountId,
) -> Result<(Vec<WireEvent>, Vec<WireShared>), StoreError> {
    let (mut own, mut shared) = (Vec::new(), Vec::new());
    for pending in reader.pending(account)? {
        let read = if pending.own {
            serde_json::from_str(&pending.envelope).map(|wire| own.push(wire))
        } else {
            serde_json::from_str(&pending.envelope).map(|wire| shared.push(wire))
        };
        if let Err(error) = read {
            tracing::warn!(%error, machine = %pending.machine, sequence = pending.sequence, "an event waiting for its key doesn't read");
        }
    }
    Ok((own, shared))
}

/// `wire` waiting, with `envelope` as what the store keeps of it.
fn waiting(own: bool, wire: &WireEvent, envelope: &str) -> PendingEvent {
    PendingEvent {
        own,
        machine: wire.machine,
        sequence: wire.sequence,
        scope: wire.scope,
        envelope: envelope.to_owned(),
    }
}

fn serialized(value: &impl serde::Serialize) -> String {
    // Wire types always serialize; an empty envelope would only be skipped.
    serde_json::to_string(value).unwrap_or_default()
}

/// The keys of the Account a round is for, shared with the store's thread.
pub(super) type Keys = Arc<AccountKeys>;

#[cfg(test)]
mod tests;
