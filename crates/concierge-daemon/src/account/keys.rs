//! Each Account's key and the Recovery key that wraps it (ADR 0098).
//!
//! The Machine that makes an Account makes its Account key, and a Recovery
//! key the user writes down. The server keeps the Account key wrapped with
//! the Recovery key and hands it to every Machine that signs in. A Machine
//! that signs in without the Recovery key, or with a wrong one, is signed
//! in but locked: it keeps the token and the wrapped key, syncs nothing, and
//! says the Recovery key is needed until [`Accounts::unlock`] gets it.
//!
//! A Recovery key the user has to see, the one made with the Account or by
//! [`Accounts::new_recovery_key`], stays in memory until the user says they
//! kept it. It is never written down here.

use std::fmt;

use concierge_core::AccountId;
use concierge_crypto::{
    AccountKey, CollaboratorKeyPair, CryptoError, PublicKey, RecoveryKey, WrappedKey, scope_id,
    unwrap, wrap,
};
use concierge_protocol::{AccountKeyStatus, Failure, FailureKind};
use concierge_sync::client::SyncClient;
use concierge_sync::wire::{MachineToken, NewAccountKeys, SignedIn};
use uuid::Uuid;

use super::Accounts;
use super::words::sync_failure;

/// What a locked Account says in Settings.
pub(crate) const LOCKED: &str = "This Machine needs the Account's Recovery key before it can \
    read or send anything. Enter the Recovery key to start syncing.";

/// What a Recovery key that doesn't open the Account key gets.
const WRONG_KEY: &str = "That Recovery key doesn't open this Account's key. Check it against the \
    one you wrote down. If someone made a new Recovery key since this Machine signed in, sign it \
    out and in again with the new one.";

/// What a sign-in with a wrong Recovery key leaves as its notice.
const WRONG_KEY_AT_SIGN_IN: &str = "Signed in, but that Recovery key doesn't open the Account's \
    key, so this Machine syncs nothing yet. Enter the right Recovery key to unlock it.";

/// Why a locked Account can't get a new Recovery key here.
const UNLOCK_FIRST: &str =
    "Unlock the Account with its Recovery key first. Only then can this Machine make a new one.";

/// What an Account key that isn't the one the server hands the public key
/// of gets: another Machine made a second one, or the server swapped it.
const NOT_THE_ACCOUNTS_KEY: &str = "That Recovery key opens a key, but not the one the Sync \
    server knows this Account by, so this Machine stays locked. Compare the Account's \
    fingerprint on its other Machines.";

/// What a sign-in to an Account whose server holds its public key but no
/// wrapped key gets: making a new key would split the Account in two.
const NO_WRAPPED_KEY: &str = "Signed in, but the Sync server holds no key for this Account \
    that a Recovery key opens, so this Machine syncs nothing. Make a new Recovery key on one of \
    the Account's other Machines, then sign this one out and in again.";

/// Why an Account with no wrapped key can't be unlocked.
const NOTHING_TO_UNLOCK: &str = "The Sync server gave this Machine no key for this Account. Sign \
    the Machine out and in again.";

/// What an Account needs an unlocked Account key for, and holds once it has
/// one: the key, and the Collaborator key pair every Machine of the Account
/// derives from it.
pub(crate) struct AccountKeys {
    key: AccountKey,
    pair: CollaboratorKeyPair,
}

impl fmt::Debug for AccountKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountKeys")
            .field("public", &self.pair.public().fingerprint())
            .finish_non_exhaustive()
    }
}

impl AccountKeys {
    pub(crate) fn new(key: AccountKey) -> Self {
        let pair = CollaboratorKeyPair::of(&key);
        Self { key, pair }
    }

    /// The Account key, which every other key is derived from.
    pub(crate) const fn key(&self) -> &AccountKey {
        &self.key
    }

    /// The key pair Task keys are sealed to.
    pub(crate) const fn pair(&self) -> &CollaboratorKeyPair {
        &self.pair
    }

    /// The Account's public key for Collaborators.
    pub(crate) fn public(&self) -> PublicKey {
        self.pair.public()
    }

    /// The id a Skill called `name` is filed under on the server: one only
    /// the Account can make, so the server can't test a guess at a name.
    pub(crate) fn skill_scope(&self, name: &str) -> Uuid {
        scope_id(&self.key, "skill", name.as_bytes())
    }
}

/// The keys a Machine makes for an Account that doesn't exist yet.
pub(super) struct Made {
    key: AccountKey,
    recovery: RecoveryKey,
    wrapped: String,
}

impl Made {
    /// A new Account key, and a new Recovery key that wraps it.
    pub(super) fn new() -> Result<Self, Failure> {
        let key = AccountKey::generate().map_err(|error| crypto_failure(&error))?;
        let recovery = RecoveryKey::generate().map_err(|error| crypto_failure(&error))?;
        let wrapped = wrap(&key, &recovery)
            .map_err(|error| crypto_failure(&error))?
            .to_base64();
        Ok(Self {
            key,
            recovery,
            wrapped,
        })
    }

    /// What the server keeps of them.
    pub(super) fn for_server(&self) -> NewAccountKeys {
        NewAccountKeys {
            wrapped_key: self.wrapped.clone(),
            public_key: CollaboratorKeyPair::of(&self.key).public().to_base64(),
        }
    }
}

/// What a sign-in leaves of the Account's keys.
#[derive(Default)]
pub(super) struct Resolved {
    /// The Account key, unless the Machine is locked.
    pub(super) key: Option<AccountKey>,
    /// The wrapped key the server keeps.
    pub(super) wrapped: Option<String>,
    /// The public key the server hands out.
    pub(super) public: Option<String>,
    /// A Recovery key the user has to see once.
    pub(super) show: Option<RecoveryKey>,
    /// What the user should know.
    pub(super) notice: Option<String>,
}

/// Settles the Account key after the server answered a sign-in with
/// `signed`: the keys this Machine `made`, if the server kept them; the one
/// `recovery` unwraps; or none, and the Machine is locked. An Account the
/// server holds no key for gets one made now.
pub(super) async fn resolve(
    client: &SyncClient,
    signed: &SignedIn,
    made: Option<Made>,
    recovery: Option<RecoveryKey>,
) -> Resolved {
    match (&signed.wrapped_key, made) {
        (Some(wrapped), Some(made)) if *wrapped == made.wrapped => Resolved {
            key: Some(made.key),
            wrapped: Some(made.wrapped),
            public: signed.public_key.clone(),
            show: Some(made.recovery),
            notice: None,
        },
        (Some(wrapped), _) => {
            let opened = recovery.as_ref().map(|recovery| {
                open(wrapped, recovery)
                    .and_then(|key| is_known_by(key, signed.public_key.as_deref()))
            });
            let notice = match &opened {
                Some(Err(failure)) if failure.message == NOT_THE_ACCOUNTS_KEY => {
                    Some(NOT_THE_ACCOUNTS_KEY.to_owned())
                }
                Some(Err(_)) => Some(WRONG_KEY_AT_SIGN_IN.to_owned()),
                _ => None,
            };
            Resolved {
                key: opened.and_then(Result::ok),
                wrapped: Some(wrapped.clone()),
                public: signed.public_key.clone(),
                show: None,
                notice,
            }
        }
        // Another Machine gave the Account its keys: a second key would
        // leave the Account's Machines unable to read each other.
        (None, None) if signed.public_key.is_some() => Resolved {
            public: signed.public_key.clone(),
            notice: Some(NO_WRAPPED_KEY.to_owned()),
            ..Resolved::default()
        },
        (None, made) => give_keys(client, &signed.token, made).await,
    }
}

/// `key`, if it is the one whose public key the server hands out as the
/// Account's, or the server hands out none.
pub(super) fn is_known_by(key: AccountKey, public: Option<&str>) -> Result<AccountKey, Failure> {
    let Some(public) = public else {
        return Ok(key);
    };
    let derived = CollaboratorKeyPair::of(&key).public().to_base64();
    let known = PublicKey::from_base64(public).map(|known| known.to_base64());
    if known.is_ok_and(|known| known == derived) {
        Ok(key)
    } else {
        tracing::warn!(
            "a Recovery key opened an Account key the server doesn't know the Account by"
        );
        Err(Failure::new(
            FailureKind::InvalidRequest,
            NOT_THE_ACCOUNTS_KEY,
        ))
    }
}

/// Makes keys for an Account the server holds none for, as one made before
/// Machines sent keys, and gives the server the wrapped key and the public
/// key.
async fn give_keys(client: &SyncClient, token: &MachineToken, made: Option<Made>) -> Resolved {
    let made = match made.map_or_else(Made::new, Ok) {
        Ok(made) => made,
        Err(failure) => {
            return Resolved {
                notice: Some(failure.message),
                ..Resolved::default()
            };
        }
    };
    let public = made.for_server().public_key;
    match client
        .replace_account_key(token, &made.wrapped, Some(&public))
        .await
    {
        Ok(()) => Resolved {
            key: Some(made.key),
            wrapped: Some(made.wrapped),
            public: Some(public),
            show: Some(made.recovery),
            notice: None,
        },
        Err(error) => Resolved {
            notice: Some(format!(
                "Signed in, but the Account has no key yet and the server didn't take the one \
                 this Machine made: {} Sign the Machine out and in again to try again.",
                sync_failure(&error, client.address()).message
            )),
            ..Resolved::default()
        },
    }
}

/// The Account key `wrapped` holds, opened with `recovery`.
fn open(wrapped: &str, recovery: &RecoveryKey) -> Result<AccountKey, Failure> {
    let wrapped = WrappedKey::from_base64(wrapped).map_err(|_| {
        Failure::new(
            FailureKind::SyncServer,
            "The Sync server keeps a wrapped key for this Account that isn't one.",
        )
    })?;
    unwrap(&wrapped, recovery).map_err(|error| match error {
        CryptoError::WrongRecoveryKey => Failure::new(FailureKind::InvalidRequest, WRONG_KEY),
        other => crypto_failure(&other),
    })
}

/// Reads a Recovery key the user typed.
pub(super) fn parse(text: &str) -> Result<RecoveryKey, Failure> {
    RecoveryKey::parse(text).map_err(|error| {
        let reason = match error {
            CryptoError::BadRecoveryKey { reason } => reason,
            other => other.to_string(),
        };
        Failure::new(
            FailureKind::InvalidRequest,
            format!(
                "That isn't a Recovery key: {reason}. A Recovery key is 32 letters and digits."
            ),
        )
    })
}

fn crypto_failure(error: &CryptoError) -> Failure {
    tracing::error!(%error, "a key operation failed");
    Failure::new(
        FailureKind::Internal,
        format!("Couldn't make or open a key: {error}."),
    )
}

impl Accounts {
    /// The keys of every Account this Machine is signed in to.
    pub(crate) fn keys_status(&self) -> Vec<AccountKeyStatus> {
        self.all()
            .iter()
            .map(|account| account.key_status())
            .collect()
    }

    /// Opens `account`'s Account key with the Recovery key `text`, saves it
    /// and starts syncing.
    pub(crate) async fn unlock(
        &self,
        account: AccountId,
        text: &str,
    ) -> Result<Vec<AccountKeyStatus>, Failure> {
        let account = self.signed_in(account)?;
        let recovery = parse(text)?;
        if account.keys().is_none() {
            let wrapped = account
                .wrapped_key()
                .ok_or_else(|| Failure::new(FailureKind::InvalidRequest, NOTHING_TO_UNLOCK))?;
            let key = open(&wrapped, &recovery)?;
            let key = is_known_by(key, account.public_key().as_deref())?;
            account.unlock(key);
            self.inner.save().await;
            tracing::info!(account = %account.id, "unlocked an Account");
            // A round starts with the key.
            account.signal(super::Signal::SignedIn);
        }
        Ok(self.keys_status())
    }

    /// Forgets `account`'s Recovery key waiting to be shown.
    pub(crate) fn recovery_key_seen(
        &self,
        account: AccountId,
    ) -> Result<Vec<AccountKeyStatus>, Failure> {
        self.signed_in(account)?.forget_recovery_key();
        Ok(self.keys_status())
    }

    /// Makes a new Recovery key for `account`, gives the server the Account
    /// key wrapped with it, and keeps it to be shown once.
    pub(crate) async fn new_recovery_key(
        &self,
        account: AccountId,
    ) -> Result<Vec<AccountKeyStatus>, Failure> {
        let account = self.signed_in(account)?;
        let keys = account
            .keys()
            .ok_or_else(|| Failure::new(FailureKind::InvalidRequest, UNLOCK_FIRST))?;
        let recovery = RecoveryKey::generate().map_err(|error| crypto_failure(&error))?;
        let wrapped = wrap(keys.key(), &recovery)
            .map_err(|error| crypto_failure(&error))?
            .to_base64();
        let public = keys.public().to_base64();
        account
            .client()
            .replace_account_key(account.token(), &wrapped, Some(&public))
            .await
            .map_err(|error| sync_failure(&error, account.client().address()))?;
        account.replace_recovery_key(wrapped, recovery);
        self.inner.save().await;
        tracing::info!(account = %account.id, "made a new Recovery key");
        Ok(self.keys_status())
    }
}

/// `key` as `accounts.json` keeps it.
pub(super) fn to_text(key: &AccountKey) -> String {
    key.to_base64()
}

/// The fingerprint of the public key `text`, in standard base64, or empty
/// for one that isn't a key.
pub(super) fn fingerprint_of(text: &str) -> String {
    PublicKey::from_base64(text)
        .map(|public| public.fingerprint())
        .unwrap_or_default()
}
