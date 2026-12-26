//! The fingerprints of the Accounts in a shared Task (ADR 0098): what two
//! people compare to see that the server handed out no key of its own.
//!
//! A Collaborator's key is the one its invitation pinned, so every Machine
//! of the Account that started the Task shows the same one. Any other
//! Account's is pinned here the first time it is looked up, or the first
//! time it seals this Account a Task key ([`sender_keys`]). Either way, a
//! key the server hands out later that differs shows as changed.

use std::collections::HashMap;

use concierge_core::{AccountId, EmailAddress, TaskId};
use concierge_protocol::{CollaboratorKey, Failure, FailureKind};
use concierge_store::Thing;
use ensemblr_crypto::PublicKey;
use ensemblr_sync::client::SyncClient;
use ensemblr_sync::wire::{MachineToken, SharedEvent};

use super::{ServerSession, session_for};
use crate::registry::{Shared, internal};
use crate::store::StoreFailure;

/// The meta key, one per Account, of the public key this Machine pinned for
/// an Account no invitation it holds pinned.
pub(super) const PINNED_KEY: &str = "pinned-key";

/// One Account in the Task, with the key its invitation pinned, if any.
struct Member {
    account: AccountId,
    email: EmailAddress,
    pinned: Option<String>,
}

/// The fingerprint of each Account in `task`: the one that started it,
/// then its Collaborators, this Machine's own Account among them. The
/// server is asked for each one's key now; one it can't be asked about
/// shows its pinned key, unchanged.
///
/// # Errors
///
/// A [`Failure`] when the Task's Account isn't one this Machine is signed
/// in to, or the store can't be read or written.
pub(crate) async fn collaborator_keys(
    shared: &Shared,
    task: TaskId,
) -> Result<Vec<CollaboratorKey>, Failure> {
    let session = session_for(shared, &Thing::Task(task)).ok_or_else(|| {
        Failure::new(
            FailureKind::InvalidRequest,
            "This Task isn't in an Account this Machine is signed in to.",
        )
    })?;
    let me = shared
        .accounts
        .get(session.account)
        .map(|account| account.me())
        .ok_or_else(|| {
            Failure::new(
                FailureKind::InvalidRequest,
                "This Machine isn't signed in to that Account.",
            )
        })?;
    let (sharing, pinned) = shared
        .store
        .read(move |reader| Ok((reader.sharing(task)?, reader.pinned_keys(task)?)))
        .await
        .map_err(|error| internal(&error))?;
    let starter = sharing.owner.map_or_else(
        || (me.account, me.email.clone()),
        |owner| (owner.account, owner.email),
    );
    let members = std::iter::once(Member {
        account: starter.0,
        email: starter.1,
        pinned: None,
    })
    .chain(
        sharing
            .collaborators
            .into_iter()
            .filter(|shared| !shared.removed)
            .map(|shared| Member {
                pinned: pinned
                    .iter()
                    .find(|(account, _)| *account == shared.account.account)
                    .and_then(|(_, key)| key.clone()),
                account: shared.account.account,
                email: shared.account.email,
            }),
    );
    let own = session.keys.as_ref().map(|keys| keys.public().to_base64());
    let mut keys = Vec::new();
    for member in members {
        let current = current_key(&session, &member.email).await;
        let key = if member.account == me.account {
            fingerprint(own.as_deref(), current.as_deref())
        } else {
            let pinned = match member.pinned {
                Some(pinned) => Some(pinned),
                None => pin(shared, member.account, current.as_deref())
                    .await
                    .map_err(|error| internal(&error))?,
            };
            fingerprint(pinned.as_deref(), current.as_deref())
        };
        keys.push(CollaboratorKey {
            account: member.account,
            email: member.email.to_string(),
            fingerprint: key.0,
            changed: key.1,
        });
    }
    Ok(keys)
}

/// The public keys of the Accounts in `shared` that seal Task keys to
/// `account`, which those keys open only as theirs (ADR 0098): the one this
/// Machine pinned for each, or else the one the server hands out now,
/// pinned from here on. An Account whose key can't be had is left out, and
/// the keys it sealed wait for a later pull.
///
/// The senders of the keys still waiting count too: a lookup that failed once
/// is tried again with the next page, not only with another seal. `shared` is
/// the daemon, `client` and `token` reach the server, `account` is the one the
/// keys are sealed to and `events` the page.
pub(super) async fn sender_keys(
    shared: &Shared,
    client: &SyncClient,
    token: &MachineToken,
    account: AccountId,
    events: &[SharedEvent],
) -> HashMap<AccountId, PublicKey> {
    let waiting = match shared
        .store
        .read(move |reader| super::inbound::waited(reader, account))
        .await
    {
        Ok((_, waiting)) => waiting,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the events waiting for their keys");
            Vec::new()
        }
    };
    let mut senders: Vec<AccountId> = events
        .iter()
        .chain(&waiting)
        .filter(|event| {
            event
                .event
                .sealed
                .iter()
                .any(|sealed| sealed.account == account)
        })
        .map(|event| event.account)
        .collect();
    senders.sort_unstable();
    senders.dedup();
    let mut keys = HashMap::new();
    for sender in senders {
        let pinned = match pin(shared, sender, None).await {
            Ok(None) => {
                let current = match client.account_by_id(token, sender).await {
                    Ok(found) => found.public_key,
                    Err(error) => {
                        tracing::debug!(%sender, %error, "couldn't ask the server for an Account's key");
                        None
                    }
                };
                pin(shared, sender, current.as_deref()).await
            }
            pinned => pinned,
        };
        let pinned = match pinned {
            Ok(pinned) => pinned,
            Err(error) => {
                tracing::warn!(%sender, %error, "couldn't pin an Account's key, so what it sealed waits");
                continue;
            }
        };
        match pinned.as_deref().map(PublicKey::from_base64) {
            Some(Ok(key)) => {
                keys.insert(sender, key);
            }
            Some(Err(error)) => {
                tracing::warn!(%sender, %error, "the key pinned for an Account doesn't read");
            }
            None => {
                tracing::info!(%sender, "no key for the Account that sealed this one a Task key yet");
            }
        }
    }
    keys
}

/// The key the server hands out for `email` now, if it answers.
async fn current_key(session: &ServerSession, email: &EmailAddress) -> Option<String> {
    match session.client.find_account(&session.token, email).await {
        Ok(found) => found.public_key,
        Err(error) => {
            tracing::debug!(%error, "couldn't ask the server for an Account's key");
            None
        }
    }
}

/// The key this Machine pinned for `account`, pinning `current` if it had
/// none. `shared` holds the store. `None` when there is no pin and no
/// `current` to make one of.
///
/// # Errors
///
/// A [`StoreFailure`] when the pin can't be read or kept: a key that can't
/// be pinned mustn't be trusted, or a later one the server swapped in would
/// pass for the first.
pub(crate) async fn pin(
    shared: &Shared,
    account: AccountId,
    current: Option<&str>,
) -> Result<Option<String>, StoreFailure> {
    let name = super::account_key(PINNED_KEY, account);
    let pinned = shared.store.meta(&name).await?;
    if pinned.is_some() {
        return Ok(pinned);
    }
    let Some(current) = current else {
        return Ok(None);
    };
    shared
        .store
        .append_with_meta(Vec::new(), vec![(name, current.to_owned())])
        .await?;
    Ok(Some(current.to_owned()))
}

/// The fingerprint of `trusted`, or of `current` when nothing is trusted
/// yet, and whether `current` differs from `trusted`.
fn fingerprint(trusted: Option<&str>, current: Option<&str>) -> (String, bool) {
    let shown = trusted
        .or(current)
        .and_then(|text| PublicKey::from_base64(text).ok())
        .map(|public| public.fingerprint())
        .unwrap_or_default();
    let changed =
        matches!((trusted, current), (Some(trusted), Some(current)) if trusted != current);
    (shown, changed)
}

#[cfg(test)]
mod tests {
    use concierge_core::AccountId;
    use ensemblr_crypto::{AccountKey, CollaboratorKeyPair};
    use uuid::Uuid;

    use super::{PINNED_KEY, fingerprint, pin};
    use crate::layout::Layout;
    use crate::registry::Shared;
    use crate::store::StoreHandle;

    fn public(byte: u8) -> String {
        CollaboratorKeyPair::of(&AccountKey::from_bytes([byte; 32]))
            .public()
            .to_base64()
    }

    /// A state over a fresh store, and a second connection to its database
    /// to break the meta table with.
    ///
    /// Returns the temporary directory, the state and the connection.
    fn broken() -> (tempfile::TempDir, Shared, rusqlite::Connection) {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("concierge.db");
        let (store, _thread) = StoreHandle::open(&database).unwrap();
        let path = directory.path().to_owned();
        let shared = Shared::for_tests(
            store,
            Layout::new(path.clone(), path.clone()),
            path,
            "none in this test",
            0,
        );
        let raw = rusqlite::Connection::open(&database).unwrap();
        (directory, shared, raw)
    }

    /// The bytes the database holds under `name`, in hex.
    ///
    /// `raw` is a connection to the store's database. Returns the value.
    fn held(raw: &rusqlite::Connection, name: &str) -> String {
        raw.query_row(
            "SELECT hex(CAST(value AS BLOB)) FROM meta WHERE key = ?1",
            [name],
            |row| row.get(0),
        )
        .unwrap()
    }

    /// Text that isn't UTF-8 fails to read as a string.
    #[tokio::test]
    async fn a_pin_that_cant_be_read_isnt_replaced_by_the_key_the_server_gives_now() {
        let (_directory, shared, raw) = broken();
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let name = crate::sync::account_key(PINNED_KEY, account);
        raw.execute(
            "INSERT INTO meta (key, value) VALUES (?1, CAST(X'FF' AS TEXT))",
            [&name],
        )
        .unwrap();

        let pinned = pin(&shared, account, Some(&public(2))).await;

        assert!(pinned.is_err(), "{pinned:?}");
        assert_eq!(held(&raw, &name), "FF");
    }

    #[tokio::test]
    async fn a_key_that_cant_be_pinned_isnt_trusted() {
        let (_directory, shared, raw) = broken();
        raw.execute_batch(
            "CREATE TRIGGER no_meta BEFORE INSERT ON meta BEGIN SELECT RAISE(ABORT, 'no'); END",
        )
        .unwrap();
        let account = AccountId::from_uuid(Uuid::from_u128(1));

        let pinned = pin(&shared, account, Some(&public(2))).await;

        assert!(pinned.is_err(), "{pinned:?}");
    }

    #[test]
    fn a_pinned_key_shows_and_a_different_one_from_the_server_is_changed() {
        let (pinned, other) = (public(1), public(2));

        let (shown, changed) = fingerprint(Some(&pinned), Some(&pinned));
        assert_eq!(shown.len(), 39);
        assert!(!changed);
        let (swapped, changed) = fingerprint(Some(&pinned), Some(&other));
        assert_eq!(swapped, shown, "the pinned key is what shows");
        assert!(changed);
        assert!(
            !fingerprint(Some(&pinned), None).1,
            "no answer is no change"
        );
        assert_eq!(fingerprint(None, None).0, "");
    }
}
