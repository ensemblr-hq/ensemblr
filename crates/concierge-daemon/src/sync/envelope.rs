//! The envelope of an event a Machine sends the Sync server, its encrypted
//! payload, and the event a pull brings back (ADR 0098).
//!
//! The server reads the envelope and nothing else. The payload is the
//! event's JSON exactly as the log holds it, encrypted with AES-256-GCM-SIV
//! under the key the envelope names, with a nonce from the event's Machine
//! and sequence number and the rest of the envelope as the associated data
//! ([`WireEvent::associated_data`]). The key is the one the store named when
//! the event was written ([`Outgoing::seal`]), so encrypting the event again
//! gives the same bytes and a retried push passes the server's conflict
//! check (ADR 0073):
//!
//! - `task:<epoch>`: the Task's key of that epoch, derived from the Account
//!   key for a Task this Account started, or the one another Account sealed
//!   to this one;
//! - `project:<id>`: the Project's key;
//! - `account`: the Account events key.

use std::collections::HashMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use concierge_core::{AccountId, MachineId, TaskId};
use concierge_crypto::{
    CryptoError, EventKey, PublicKey, SealedKey, account_events_key, open_task_key, project_key,
    task_key,
};
use concierge_event::{
    BlobHash, Event, EventId, FileContent, FilesEvent, Hlc, Replicated, TaskEvent, decode_event,
    is_tombstone, tombstone_of,
};
use concierge_store::{Outgoing, Reader, StoreError, TaskKey};
use concierge_sync::wire::{SealedKeyFor, WireEvent};

use crate::account::AccountKeys;

/// The name of the Account events key.
const ACCOUNT_KEY: &str = "account";

/// A pulled event this version can't take in at all.
#[derive(Debug, thiserror::Error)]
pub(super) enum Unreadable {
    /// A clock reading no Machine writes.
    #[error("{0} isn't a clock reading")]
    Clock(i64),
}

/// What an event says to the server beyond its Task.
#[derive(Debug, Default)]
struct Facts {
    starts_task: bool,
    invites: Option<AccountId>,
    removes: Option<AccountId>,
    blobs: Vec<BlobHash>,
}

/// The keys of one Account, as encrypting and decrypting its events reads
/// them: the Account key, the Task keys other Accounts sealed to it that
/// the store keeps, and those opened from what a pull just brought.
pub(super) struct Keyring<'a> {
    reader: &'a Reader,
    account: AccountId,
    keys: &'a AccountKeys,
    opened: HashMap<(TaskId, u32), EventKey>,
    /// The public keys of the Accounts that seal this one Task keys.
    senders: HashMap<AccountId, PublicKey>,
}

impl<'a> Keyring<'a> {
    pub(super) fn new(reader: &'a Reader, account: AccountId, keys: &'a AccountKeys) -> Self {
        Self {
            reader,
            account,
            keys,
            opened: HashMap::new(),
            senders: HashMap::new(),
        }
    }

    /// Opens Task keys sealed to this Account only as sealed by the Account
    /// `senders` gives each key of ([`fingerprints::sender_keys`]).
    ///
    /// [`fingerprints::sender_keys`]: super::fingerprints::sender_keys
    pub(super) fn trusting(mut self, senders: HashMap<AccountId, PublicKey>) -> Self {
        self.senders = senders;
        self
    }

    /// The key `name` names for an event of `task`, or `None` for a name
    /// this version doesn't know. A Task key this Account was given wins
    /// over the one derived from its own key, which only a Task it started
    /// uses.
    fn key(&self, name: &str, task: Option<TaskId>) -> Result<Option<EventKey>, StoreError> {
        let account = self.keys.key();
        if name == ACCOUNT_KEY {
            return Ok(Some(account_events_key(account)));
        }
        if let Some(project) = name.strip_prefix("project:") {
            return Ok(project
                .parse()
                .ok()
                .map(|project| project_key(account, project)));
        }
        let (Some(epoch), Some(task)) = (
            name.strip_prefix("task:")
                .and_then(|epoch| epoch.parse::<u32>().ok()),
            task,
        ) else {
            return Ok(None);
        };
        if let Some(key) = self.opened.get(&(task, epoch)) {
            return Ok(Some(key.clone()));
        }
        let held = self
            .reader
            .task_keys(self.account, task)?
            .into_iter()
            .find(|held| held.epoch == epoch)
            .and_then(|held| EventKey::from_base64(&held.key).ok());
        Ok(Some(
            held.unwrap_or_else(|| task_key(account, task.uuid(), epoch)),
        ))
    }

    /// The Task keys `envelopes` carry sealed to this Account, each with
    /// the Account whose Machine wrote it, opened. A key counts only if it
    /// opens as sealed by that Account's key, and the event that carries it
    /// opens with it, or with a key this Account already has: the envelope
    /// is authenticated, so a server can't hand a key on with another event.
    /// They are used from now on, and returned for the store to keep.
    pub(super) fn open_sealed<'w>(
        &mut self,
        envelopes: impl IntoIterator<Item = (&'w WireEvent, AccountId)>,
    ) -> Result<Vec<TaskKey>, StoreError> {
        let mut kept = Vec::new();
        for (envelope, sender) in envelopes {
            let Some(task) = envelope.task.filter(|_| !envelope.tombstone) else {
                continue;
            };
            let candidates = self.unseal(envelope, task, sender);
            if candidates.is_empty() {
                continue;
            }
            let before = self.opened.clone();
            self.opened.extend(
                candidates
                    .iter()
                    .map(|(epoch, key)| ((task, *epoch), key.clone())),
            );
            if self.open(envelope)?.is_some() {
                kept.extend(candidates.into_iter().map(|(epoch, key)| TaskKey {
                    task,
                    epoch,
                    key: key.to_base64(),
                }));
            } else {
                tracing::warn!(%task, sequence = envelope.sequence, "left out Task keys whose event doesn't open with them");
                self.opened = before;
            }
        }
        Ok(kept)
    }

    /// The keys of `task` that `envelope` seals to this Account, as sealed
    /// by `sender`. None when this Machine has no key for `sender`.
    fn unseal(
        &self,
        envelope: &WireEvent,
        task: TaskId,
        sender: AccountId,
    ) -> Vec<(u32, EventKey)> {
        let mine = envelope
            .sealed
            .iter()
            .filter(|sealed| sealed.account == self.account);
        let public = if sender == self.account {
            Some(self.keys.public())
        } else {
            self.senders.get(&sender).copied()
        };
        let Some(public) = public else {
            if mine.clone().next().is_some() {
                tracing::warn!(%task, %sender, "left out Task keys sealed by an Account whose key this Machine doesn't have");
            }
            return Vec::new();
        };
        mine.filter_map(|sealed| {
                let opened = SealedKey::from_base64(&sealed.key).and_then(|key| {
                    open_task_key(self.keys.pair(), &public, task.uuid(), sealed.epoch, &key)
                });
                match opened {
                    Ok(key) => Some((sealed.epoch, key)),
                    Err(error) => {
                        tracing::warn!(%task, epoch = sealed.epoch, %error, "a Task key sealed to this Account doesn't open");
                        None
                    }
                }
            })
            .collect()
    }

    /// `outgoing`, one of this Machine's own events, as the server takes it:
    /// the envelope read from the event, the payload encrypted. A tombstone
    /// goes as one, with no payload.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when the store can't say what the event is
    /// about, and [`StoreError::Unwritable`] when it can't be encrypted.
    pub(super) fn seal(&self, outgoing: &Outgoing) -> Result<WireEvent, StoreError> {
        let event = &outgoing.event;
        let tombstone = is_tombstone(&event.payload);
        let (facts, scope) = if tombstone {
            (Facts::default(), event.task.map(TaskId::uuid))
        } else {
            let skill = |name: &str| self.keys.skill_scope(name);
            (
                facts_of(&event.payload),
                self.reader.wire_scope(&event.payload, &skill)?,
            )
        };
        let name = outgoing
            .seal
            .clone()
            .unwrap_or_else(|| fallback_seal(event.task));
        let mut blobs = facts.blobs;
        blobs.sort_unstable_by_key(|blob| *blob.as_bytes());
        blobs.dedup();
        let mut wire = WireEvent {
            machine: event.id.machine,
            sequence: event.id.sequence,
            hlc: event.at.to_packed(),
            task: event.task,
            scope,
            key: name,
            starts_task: facts.starts_task,
            invites: facts.invites,
            removes: facts.removes,
            sealed: outgoing
                .sealed
                .iter()
                .map(|sealed| SealedKeyFor {
                    account: sealed.account,
                    epoch: sealed.epoch,
                    key: sealed.key.clone(),
                })
                .collect(),
            blobs,
            tombstone,
            payload: String::new(),
        };
        if tombstone {
            return Ok(wire);
        }
        let key = self
            .key(&wire.key, wire.task)?
            .ok_or_else(|| unwritable(&format!("no key is called \"{}\"", wire.key)))?;
        let sealed = key
            .seal(
                wire.machine.uuid(),
                wire.sequence,
                &wire.associated_data(),
                event.payload.as_bytes(),
            )
            .map_err(|error| unwritable(&error.to_string()))?;
        wire.payload = STANDARD.encode(sealed);
        Ok(wire)
    }

    /// The event `wire` stands for, decrypted, as the store takes it in; a
    /// tombstone as the store writes one. `None` when this Machine has no
    /// key that opens it yet, or it was changed on its way.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when the store can't be read.
    pub(super) fn open(&self, wire: &WireEvent) -> Result<Option<Replicated>, StoreError> {
        let Some(at) = Hlc::from_packed(wire.hlc) else {
            return Ok(None);
        };
        let payload = if wire.tombstone {
            tombstone_of(wire.task)
        } else {
            let Some(key) = self.key(&wire.key, wire.task)? else {
                return Ok(None);
            };
            match decrypt(&key, wire) {
                Ok(payload) => payload,
                Err(_) => return Ok(None),
            }
        };
        Ok(Some(Replicated {
            id: EventId {
                machine: wire.machine,
                sequence: wire.sequence,
            },
            at,
            task: wire.task,
            payload,
        }))
    }
}

/// The payload of `wire`, opened with `key`, as text.
fn decrypt(key: &EventKey, wire: &WireEvent) -> Result<String, CryptoError> {
    let malformed = || CryptoError::Malformed { what: "payload" };
    let sealed = STANDARD.decode(&wire.payload).map_err(|_| malformed())?;
    let plain = key.open(
        wire.machine.uuid(),
        wire.sequence,
        &wire.associated_data(),
        &sealed,
    )?;
    String::from_utf8(plain).map_err(|_| malformed())
}

/// Checks `wire`'s clock reading, which no Machine writes wrong: a server
/// that sends one sends a bad event.
pub(super) fn check_clock(wire: &WireEvent) -> Result<(), Unreadable> {
    Hlc::from_packed(wire.hlc)
        .map(drop)
        .ok_or(Unreadable::Clock(wire.hlc))
}

/// The key of an event the store named none for, written before it did.
fn fallback_seal(task: Option<TaskId>) -> String {
    task.map_or_else(|| ACCOUNT_KEY.to_owned(), |_| "task:0".to_owned())
}

fn unwritable(reason: &str) -> StoreError {
    StoreError::Unwritable {
        reason: format!("couldn't encrypt an event for the Sync server: {reason}"),
    }
}

/// What the event `payload` tells the server. An event this version can't
/// read tells it nothing.
fn facts_of(payload: &str) -> Facts {
    match decode_event(payload) {
        Ok(Some(Event::Task(TaskEvent::Created(_)))) => Facts {
            starts_task: true,
            ..Facts::default()
        },
        Ok(Some(Event::Task(TaskEvent::CollaboratorInvited { account, .. }))) => Facts {
            invites: Some(account),
            ..Facts::default()
        },
        Ok(Some(Event::Task(TaskEvent::CollaboratorRemoved { account, .. }))) => Facts {
            removes: Some(account),
            ..Facts::default()
        },
        Ok(Some(Event::Files(files))) => Facts {
            blobs: blobs_of(&files),
            ..Facts::default()
        },
        _ => Facts::default(),
    }
}

/// The blobs a `files` event names, by the names the server keeps them
/// under (ADR 0098): a Scratch's files, the parts of a transcript and a
/// Project's file. A file with no encrypted blob names none.
fn blobs_of(event: &FilesEvent) -> Vec<BlobHash> {
    let name = |content: &FileContent| match content {
        FileContent::Stored(blob) => blob.seal.map(|seal| seal.name),
        _ => None,
    };
    match event {
        FilesEvent::ScratchStored { files, .. } => files
            .iter()
            .filter_map(|file| name(&file.content))
            .collect(),
        FilesEvent::SessionStored { blob, .. } => {
            blob.seal.map(|seal| seal.name).into_iter().collect()
        }
        FilesEvent::ProjectFileStored { content, .. } => name(content).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The Machine and number of `wire`, for the waiting events.
pub(super) const fn id_of(wire: &WireEvent) -> (MachineId, u64) {
    (wire.machine, wire.sequence)
}

#[cfg(test)]
mod tests;
