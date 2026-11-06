//! Builder A: an event as it goes to the server and comes back (ADR 0098):
//! the envelope the server reads (the Subject's id in `task` and `scope`,
//! the key id `<kind>@<epoch>`, `starts_task` for a Workspace's `Created`,
//! the Collaborator fields, every blob [`SyncEvent::blobs`] names) and the
//! payload sealed under the Subject's key.
//!
//! The payload is the event's JSON exactly as the log holds it, sealed with
//! AES-256-GCM-SIV under [`subject_key`] of the Subject's kind, id and
//! epoch, with the nonce from the event's Machine and sequence number and
//! the rest of the envelope as the associated data. A Workspace another
//! Account shares with this one is sealed under the key that Account
//! sealed to it instead. The epoch and the keys an invitation seals are
//! kept the first time the event goes up, so a retry seals the same bytes.

use std::collections::HashMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::sync::SyncEvent;
use ensemblr_core::{AccountId, MachineId};
use ensemblr_crypto::{
    AccountKey, CollaboratorKeyPair, CryptoError, EventKey, PublicKey, SealedKey,
    account_events_key, open_task_key, subject_key,
};
use ensemblr_event::{BlobHash, EventId, Hlc, Recorded, Subject, SubjectKind};
use ensemblr_sync::wire::{SealedKeyFor, WireEvent};
use uuid::Uuid;

/// The key id of an event about no Subject, which Ensemblr doesn't write
/// yet: the Account events key's.
const ACCOUNT_KEY: &str = "ensemblr@0";

/// The key id of an event about `subject`, sealed in `epoch`.
pub(super) fn key_name(subject: Option<Subject>, epoch: u32) -> String {
    subject.map_or_else(
        || ACCOUNT_KEY.to_owned(),
        |subject| format!("{}@{epoch}", subject.kind.as_str()),
    )
}

/// The Subject kind and epoch a key id names: `None` for the kind of no
/// Subject, and nothing at all for a key id this version doesn't know.
pub(super) fn parse_key(name: &str) -> Option<(Option<SubjectKind>, u32)> {
    if name == ACCOUNT_KEY {
        return Some((None, 0));
    }
    let (kind, epoch) = name.rsplit_once('@')?;
    let kind = SubjectKind::find(kind, &events::KINDS)?;
    Some((Some(kind), epoch.parse().ok()?))
}

/// What an event tells the server beyond its Subject.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    pub(super) starts_task: bool,
    pub(super) invites: Option<AccountId>,
    pub(super) removes: Option<AccountId>,
    pub(super) blobs: Vec<BlobHash>,
}

/// What `event` tells the server. An event this version can't read tells
/// it nothing.
pub(super) fn facts_of(event: &Recorded<String>) -> Facts {
    if event.subject.map(|subject| subject.kind) != Some(events::WORKSPACE) {
        return Facts::default();
    }
    match ensemblr_event::from_json::<WorkspaceEvent>(&event.payload) {
        Ok(WorkspaceEvent::Created { .. }) => Facts {
            starts_task: true,
            ..Facts::default()
        },
        Ok(WorkspaceEvent::Sync(sync)) => {
            let mut blobs: Vec<BlobHash> = sync
                .blobs()
                .iter()
                .map(|blob| blob.seal.map_or(blob.hash, |seal| seal.name))
                .collect();
            blobs.sort_unstable_by_key(|blob| *blob.as_bytes());
            blobs.dedup();
            let (invites, removes) = match sync {
                SyncEvent::CollaboratorInvited { account, .. } => (Some(account), None),
                SyncEvent::CollaboratorRemoved { account } => (None, Some(account)),
                _ => (None, None),
            };
            Facts {
                starts_task: false,
                invites,
                removes,
                blobs,
            }
        }
        _ => Facts::default(),
    }
}

/// The keys of one Account, as sealing and opening its events reads them:
/// the Account key, and the Workspace keys other Accounts sealed to it.
pub(super) struct Keyring<'a> {
    key: &'a AccountKey,
    pair: &'a CollaboratorKeyPair,
    account: AccountId,
    /// By Subject and epoch.
    held: HashMap<(Uuid, u32), EventKey>,
}

impl<'a> Keyring<'a> {
    /// The keys of `account`, whose key is `key`, with `held`, the
    /// Workspace keys other Accounts sealed to it.
    pub(super) fn new(
        (account, key, pair): (AccountId, &'a AccountKey, &'a CollaboratorKeyPair),
        held: HashMap<(Uuid, u32), EventKey>,
    ) -> Self {
        Self {
            key,
            pair,
            account,
            held,
        }
    }

    /// The key of `subject` in `epoch`: one another Account sealed to this
    /// one, or else this Account's own.
    pub(super) fn key(&self, kind: Option<SubjectKind>, id: Uuid, epoch: u32) -> EventKey {
        match kind {
            None => account_events_key(self.key),
            Some(kind) => self
                .held
                .get(&(id, epoch))
                .cloned()
                .unwrap_or_else(|| subject_key(self.key, kind.as_str(), id, epoch)),
        }
    }

    /// The newest epoch of `id` another Account sealed a key of to this
    /// one, if it sealed any.
    pub(super) fn held_epoch(&self, id: Uuid) -> Option<u32> {
        self.held
            .keys()
            .filter(|(subject, _)| *subject == id)
            .map(|(_, epoch)| *epoch)
            .max()
    }

    /// `event`, one of this Machine's own, as the server takes it: sealed in
    /// `epoch`, with `sealed`, the keys it hands to Collaborators.
    pub(super) fn seal(
        &self,
        event: &Recorded<String>,
        epoch: u32,
        sealed: Vec<SealedKeyFor>,
    ) -> Result<WireEvent, CryptoError> {
        let facts = facts_of(event);
        let id = event.subject.map(|subject| subject.id);
        let mut wire = WireEvent {
            machine: event.id.machine,
            sequence: event.id.sequence,
            hlc: event.at.to_packed(),
            task: id,
            scope: id,
            key: key_name(event.subject, epoch),
            starts_task: facts.starts_task,
            invites: facts.invites,
            removes: facts.removes,
            sealed,
            blobs: facts.blobs,
            tombstone: false,
            moved_in: false,
            payload: String::new(),
        };
        let key = self.key(
            event.subject.map(|subject| subject.kind),
            id.unwrap_or_default(),
            epoch,
        );
        let sealed = key.seal(
            wire.machine.uuid(),
            wire.sequence,
            &wire.associated_data(),
            event.payload.as_bytes(),
        )?;
        wire.payload = STANDARD.encode(sealed);
        Ok(wire)
    }

    /// The event `wire` stands for, opened: `None` when its key id names no
    /// kind this version knows, this Machine has no key for it yet, or it
    /// doesn't open, as when it was changed on its way. A tombstone is
    /// `None` too: the log keeps nothing of what was removed.
    pub(super) fn open(&self, wire: &WireEvent) -> Option<Recorded<String>> {
        if wire.tombstone {
            return None;
        }
        let at = Hlc::from_packed(wire.hlc)?;
        let (kind, epoch) = parse_key(&wire.key)?;
        let subject = match (kind, wire.task) {
            (Some(kind), Some(id)) if wire.scope == Some(id) => Some(Subject { kind, id }),
            (None, None) => None,
            _ => return None,
        };
        let key = self.key(kind, wire.task.unwrap_or_default(), epoch);
        let sealed = STANDARD.decode(&wire.payload).ok()?;
        let plain = key
            .open(
                wire.machine.uuid(),
                wire.sequence,
                &wire.associated_data(),
                &sealed,
            )
            .ok()?;
        Some(Recorded {
            id: EventId {
                machine: wire.machine,
                sequence: wire.sequence,
            },
            at,
            subject,
            payload: String::from_utf8(plain).ok()?,
        })
    }

    /// The keys `wire`, an invitation or a removal from the Account that
    /// started its Workspace, seals to this Account, as `sender` sealed
    /// them; kept only if the event itself opens with one of them, so a key
    /// can't ride along on another event. A Workspace this Account started
    /// takes none (`started_here`).
    pub(super) fn unseal(
        &mut self,
        wire: &WireEvent,
        sender: &PublicKey,
        started_here: bool,
    ) -> Vec<(u32, EventKey)> {
        let Some(id) = wire.task.filter(|_| !wire.tombstone && !started_here) else {
            return Vec::new();
        };
        if wire.invites.is_none() && wire.removes.is_none() {
            return Vec::new();
        }
        let candidates: Vec<(u32, EventKey)> = wire
            .sealed
            .iter()
            .filter(|sealed| sealed.account == self.account)
            .filter_map(|sealed| {
                let key = SealedKey::from_base64(&sealed.key)
                    .and_then(|key| open_task_key(self.pair, sender, id, sealed.epoch, &key));
                match key {
                    Ok(key) => Some((sealed.epoch, key)),
                    Err(error) => {
                        tracing::warn!(%id, epoch = sealed.epoch, %error, "a Workspace key sealed to this Account doesn't open");
                        None
                    }
                }
            })
            .collect();
        if candidates.is_empty() {
            return candidates;
        }
        let before = self.held.clone();
        self.held.extend(
            candidates
                .iter()
                .map(|(epoch, key)| ((id, *epoch), key.clone())),
        );
        if self.open(wire).is_some() {
            candidates
        } else {
            tracing::warn!(%id, "left out Workspace keys whose event doesn't open with them");
            self.held = before;
            Vec::new()
        }
    }
}

/// The Machine and number of `wire`.
pub(super) const fn id_of(wire: &WireEvent) -> (MachineId, u64) {
    (wire.machine, wire.sequence)
}

#[cfg(test)]
mod tests;
