//! The Task keys an invitation or a removal carries sealed to other
//! Accounts (ADR 0098).
//!
//! An invitation carries every epoch of the Task's key so far, sealed to
//! the invited Account's public key, which the invitation also pins. A
//! removal is the last event of its epoch and carries the next epoch's key,
//! sealed to every Collaborator who stays, by the key their invitation
//! pinned. Sealing is random, so the keys are sealed here once and the store
//! keeps them beside the event.

use std::sync::Arc;

use concierge_core::AccountId;
use concierge_protocol::{Failure, FailureKind};
use concierge_store::{SealedKey, Thing};
use ensemblr_crypto::{PublicKey, seal_task_key, task_key};
use ensemblr_sync::wire::AccountInfo;

use super::Actor;
use crate::account::AccountKeys;
use crate::registry::internal;
use crate::sync::pin;

impl Actor {
    /// Every epoch of the Task's key so far, sealed to `found`, the Account
    /// being invited, whose key is pinned from here on.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the Account has no key or one other than the one
    /// pinned, or the pin or the Task's keys can't be read.
    ///
    /// The key this Machine pinned for the Account is used, or else this one,
    /// pinned from here on, as a server that swaps it mustn't get the keys.
    pub(super) async fn invitation_keys(
        &mut self,
        found: &AccountInfo,
    ) -> Result<Vec<SealedKey>, Failure> {
        let public = found
            .public_key
            .as_deref()
            .and_then(|text| PublicKey::from_base64(text).ok())
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    format!(
                        "{} has no key to share Tasks with yet. They get one when they next sign \
                         in to the server with this version of Concierge.",
                        found.email
                    ),
                )
            })?;
        let current = public.to_base64();
        let pinned = pin(&self.shared, found.id, Some(&current))
            .await
            .map_err(|error| internal(&error))?;
        if let Some(pinned) = pinned.filter(|pinned| *pinned != current) {
            let was = PublicKey::from_base64(&pinned)
                .map(|key| key.fingerprint())
                .unwrap_or_default();
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "The key the server gives for {} changed since you first saw it, so nothing \
                     was shared. You saw {was}; it now gives {}. Compare fingerprints with them \
                     before you invite them.",
                    found.email,
                    public.fingerprint()
                ),
            ));
        }
        let epoch = self.epoch().await?;
        let keys = self.task_keys()?;
        (0..=epoch)
            .map(|epoch| self.seal(&keys, found.id, &public, epoch))
            .collect()
    }

    /// The epoch after this one, which the removal names, and the Task's
    /// key of it, sealed to each Collaborator but `removed`. Returns both.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the store can't be read or the Task's Account is
    /// locked here.
    pub(super) async fn removal_keys(
        &mut self,
        removed: AccountId,
    ) -> Result<(u32, Vec<SealedKey>), Failure> {
        let next = self.epoch().await?.saturating_add(1);
        let task = self.task.id();
        let pinned = self
            .shared
            .store
            .read(move |reader| reader.pinned_keys(task))
            .await
            .map_err(|error| internal(&error))?;
        let keys = self.task_keys()?;
        let staying = self
            .company_collaborators()
            .filter(|account| *account != removed);
        let mut sealed = Vec::new();
        for account in staying {
            let public = pinned
                .iter()
                .find(|(pinned, _)| *pinned == account)
                .and_then(|(_, public)| public.as_deref())
                .and_then(|text| PublicKey::from_base64(text).ok());
            match public {
                Some(public) => sealed.push(self.seal(&keys, account, &public, next)?),
                None => {
                    tracing::warn!(%task, %account, "a Collaborator's invitation pinned no key, so it gets no key after this removal");
                }
            }
        }
        Ok((next, sealed))
    }

    /// The keys of the Account the Task lives in, which started it.
    fn task_keys(&self) -> Result<Arc<AccountKeys>, Failure> {
        let home = self.shared.store.home_now(&Thing::Task(self.task.id()));
        self.shared
            .accounts
            .of(home)
            .and_then(|account| account.keys())
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    "Unlock this Task's Account with its Recovery key first.",
                )
            })
    }

    /// The epoch of the Task's key now.
    async fn epoch(&mut self) -> Result<u32, Failure> {
        let task = self.task.id();
        self.shared
            .store
            .read(move |reader| reader.task_epoch(task))
            .await
            .map_err(|error| internal(&error))
    }

    /// The Task's key of `epoch`, sealed to `account`'s `public` key.
    fn seal(
        &self,
        keys: &AccountKeys,
        account: AccountId,
        public: &PublicKey,
        epoch: u32,
    ) -> Result<SealedKey, Failure> {
        let task = self.task.id().uuid();
        let key = task_key(keys.key(), task, epoch);
        let sealed = seal_task_key(keys.pair(), public, task, epoch, &key).map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't seal the Task's key. ({error})"),
            )
        })?;
        Ok(SealedKey {
            account,
            epoch,
            key: sealed.to_base64(),
        })
    }
}
