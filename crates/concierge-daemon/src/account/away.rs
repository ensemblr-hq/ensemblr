//! An Account that another of its Machines, or the Sync server's operator,
//! signed this Machine out of (ADR 0097). Nothing of it is deleted here: it
//! stays in `accounts.json` without a token, its stream and its things stay
//! in the store, and nothing of it syncs. Signing in again picks the stream
//! up where it stopped; removing it from this Machine is a sign-out on this
//! Machine only.

use std::sync::Arc;

use concierge_core::{AccountChoice, AccountId, EmailAddress, MachineId, TaskId};
use concierge_crypto::AccountKey;
use concierge_protocol::{AccountEntry, Failure, FailureKind};
use concierge_sync::client::ServerAddress;
use concierge_sync::wire::MachineToken;

use super::saved::Saved;
use super::{Account, Accounts, Inner, LEAVING_KEY, SIGNED_OUT_ELSEWHERE, lock};

/// The meta key for each Sync server and address this Machine signed in
/// to, which names the stream it signed in with, so a sign-in after
/// `accounts.json` couldn't be read takes the stream up again.
const STREAM_FOR: &str = "stream-for";

/// What a sign-in that took a stream up again needs: the Account it was
/// the stream of, and that Account's key if this Machine kept it.
pub(super) struct Reuse {
    pub(super) stream: MachineId,
    pub(super) account: AccountId,
    pub(super) key: Option<AccountKey>,
}

impl Saved {
    /// This entry as one signed out elsewhere: no token, and the mark.
    fn parked(self) -> Self {
        Self {
            token: MachineToken::new(String::new()),
            signed_out_elsewhere: true,
            ..self
        }
    }

    /// What the clients see of it.
    fn away_view(&self) -> Option<AccountEntry> {
        Some(AccountEntry {
            account: self.account_id()?,
            server: self.server.clone(),
            email: self.email.clone(),
            alias: self.alias.clone(),
            machines: Vec::new(),
            problem: None,
            sync: None,
            signed_out_elsewhere: true,
        })
    }
}

impl Inner {
    /// Keeps `account`, which the server says this Machine isn't signed in
    /// to any more, as signed out elsewhere: it leaves the signed-in ones
    /// and its push task and engine stop, with a notice saying so. Returns
    /// whether this Machine still held it.
    pub(super) async fn park(&self, account: &Arc<Account>) -> bool {
        let held = {
            let mut sign_in = self.sign_in.lock().await;
            let held = {
                let mut list = lock(&self.list);
                let before = list.len();
                list.retain(|known| !Arc::ptr_eq(known, account));
                list.len() != before
            };
            if held {
                lock(&self.away).push(account.saved_now().parked());
                sign_in.notice = Some(SIGNED_OUT_ELSEWHERE.to_owned());
            }
            held
        };
        if held {
            account.retire();
            self.save().await;
        }
        held
    }

    /// Takes the Account signed out elsewhere at `account` out of the list.
    pub(super) fn unpark(&self, account: AccountId) -> Option<Saved> {
        let mut away = lock(&self.away);
        let at = away
            .iter()
            .position(|saved| saved.account_id() == Some(account))?;
        Some(away.remove(at))
    }

    /// The stream a sign-in to `server` as `email` takes up again, if this
    /// Machine has one: that of the Account signed out elsewhere there, or
    /// the one it last signed in there with, while no signed-in Account has
    /// it.
    pub(super) async fn reuse_for(
        &self,
        server: &ServerAddress,
        email: &EmailAddress,
    ) -> Option<Reuse> {
        let parked = lock(&self.away)
            .iter()
            .find(|saved| saved.address().as_ref() == Some(server) && saved.email == email.as_str())
            .cloned();
        if let Some(saved) = parked {
            return Some(Reuse {
                stream: saved.stream_id()?,
                account: saved.account_id()?,
                key: saved
                    .key
                    .as_ref()
                    .and_then(|key| AccountKey::from_base64(&key.0).ok()),
            });
        }
        let named = self
            .store
            .meta(&stream_for(server, email))
            .await
            .ok()
            .flatten()?;
        let stream: MachineId = named.parse().ok()?;
        let account = self
            .store
            .read(concierge_store::Reader::streams)
            .await
            .ok()?
            .into_iter()
            .find_map(|(live, choice)| match choice {
                AccountChoice::Account(account) if live == stream => Some(account),
                _ => None,
            })?;
        let taken = lock(&self.list).iter().any(|known| known.id == account);
        (!taken).then_some(Reuse {
            stream,
            account,
            key: None,
        })
    }

    /// Notes that `stream` is the one this Machine signed in to `server` as
    /// `email` with.
    pub(super) async fn note_stream(
        &self,
        server: &ServerAddress,
        email: &EmailAddress,
        stream: MachineId,
    ) {
        let noted = self
            .store
            .append_with_meta(
                Vec::new(),
                vec![(stream_for(server, email), stream.to_string())],
            )
            .await;
        if let Err(error) = noted {
            tracing::warn!(%error, "couldn't note which stream an Account signs in with");
        }
    }

    /// Refuses another Account on `server` while one signed out elsewhere
    /// keeps its things there, unless it is that one, as `email`.
    pub(super) fn refuse_beside_away(
        &self,
        server: &ServerAddress,
        email: &EmailAddress,
    ) -> Result<(), Failure> {
        let away = lock(&self.away);
        match away
            .iter()
            .find(|saved| saved.address().as_ref() == Some(server) && saved.email != email.as_str())
        {
            Some(saved) => Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "This Machine was signed out of {} on {server} and still keeps its Tasks and \
                     Projects. Remove that Account from this Machine first to sign in as someone \
                     else there.",
                    saved.email
                ),
            )),
            None => Ok(()),
        }
    }
}

impl Accounts {
    /// The Accounts this Machine was signed out of elsewhere, as the clients
    /// see them.
    pub(super) fn away_views(&self) -> Vec<AccountEntry> {
        lock(&self.inner.away)
            .iter()
            .filter_map(Saved::away_view)
            .collect()
    }

    /// The Accounts this Machine was signed out of elsewhere.
    pub(crate) fn away_ids(&self) -> Vec<AccountId> {
        lock(&self.inner.away)
            .iter()
            .filter_map(Saved::account_id)
            .collect()
    }

    /// Whether this Machine was signed out of `account` elsewhere.
    pub(crate) fn is_away(&self, account: AccountId) -> bool {
        self.away_ids().contains(&account)
    }

    /// The Tasks a sign-in that took a stream over folded again since this
    /// was last asked, whose actors must read them again.
    pub(crate) fn take_taken_over(&self) -> Vec<TaskId> {
        std::mem::take(&mut *lock(&self.inner.taken_over))
    }

    /// The address of the Account signed out elsewhere at `account`.
    pub(crate) fn away_email(&self, account: AccountId) -> Option<String> {
        lock(&self.inner.away)
            .iter()
            .find(|saved| saved.account_id() == Some(account))
            .map(|saved| saved.email.clone())
    }

    /// Lists `stream`, a live stream of `account` that `accounts.json`
    /// doesn't list, as one left over from a list of Accounts that couldn't
    /// be read, among the Accounts signed out here, so Settings offers to
    /// sign in again or to remove it (ADR 0097). Needs the note of the
    /// server and address the stream signed in with; returns whether it
    /// had one.
    pub(crate) async fn park_left_over(&self, account: AccountId, stream: MachineId) -> bool {
        let prefix = format!("{STREAM_FOR}:");
        let noted = self
            .inner
            .store
            .with(move |store| store.meta_with_prefix(&prefix))
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read which stream each Account signed in with");
                Vec::new()
            });
        let wanted = stream.to_string();
        let Some((server, email)) = noted.iter().find_map(|(key, value)| {
            (*value == wanted)
                .then(|| key.strip_prefix(&format!("{STREAM_FOR}:"))?.split_once(' '))
                .flatten()
        }) else {
            return false;
        };
        let saved = Saved {
            server: server.to_owned(),
            email: email.to_owned(),
            account: account.to_string(),
            token: MachineToken::new(String::new()),
            stream: wanted,
            key: None,
            wrapped_key: None,
            public_key: None,
            signed_out_elsewhere: true,
            alias: None,
        };
        if saved.address().is_none() {
            return false;
        }
        {
            let mut away = lock(&self.inner.away);
            if away.iter().any(|known| known.account_id() == Some(account)) {
                return true;
            }
            away.push(saved);
        }
        self.inner.save().await;
        true
    }

    /// The server of the Account signed out elsewhere at `account`.
    pub(crate) fn away_server(&self, account: AccountId) -> Option<String> {
        lock(&self.inner.away)
            .iter()
            .find(|saved| saved.account_id() == Some(account))
            .map(|saved| saved.server.clone())
    }

    /// Takes the Account signed out elsewhere at `account` out of
    /// `accounts.json`, marked as being left first, so a daemon that stops
    /// before its things are gone drops them at its next start. Returns
    /// whether it was there.
    pub(crate) async fn remove_away(&self, account: AccountId) -> bool {
        if !self.is_away(account) {
            return false;
        }
        let leaving = vec![(
            crate::sync::account_key(LEAVING_KEY, account),
            "1".to_owned(),
        )];
        if let Err(error) = self.inner.store.append_with_meta(Vec::new(), leaving).await {
            tracing::warn!(%error, %account, "couldn't note that this Machine leaves an Account");
        }
        let removed = self.inner.unpark(account).is_some();
        self.inner.save().await;
        removed
    }
}

/// The meta key naming the stream of `email` on `server`.
fn stream_for(server: &ServerAddress, email: &EmailAddress) -> String {
    format!("{STREAM_FOR}:{server} {email}")
}
