//! This Machine's Accounts on Sync servers, as Settings' Account section
//! and `concierge account` show them (ADR 0065, 0070, 0097).

use concierge_core::{AccountId, MachineId, TaskId};
use serde::{Deserialize, Serialize};

use crate::wire;

/// Every Account this Machine is signed in to, and the sign-in on its way
/// (ADR 0097).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AccountsStatus {
    /// The Accounts, the earliest signed in first.
    #[serde(default)]
    pub accounts: Vec<AccountEntry>,
    /// The code the server mailed for the next Account, while the daemon
    /// waits for it, or `None`.
    #[serde(default)]
    pub signing_in: Option<PendingSignIn>,
    /// What the user should know about the last sign-in or sign-out, such
    /// as another Machine signing this one out of an Account, or a code
    /// that expired, or `None`.
    #[serde(default)]
    pub notice: Option<String>,
}

/// A code on its way: what the next
/// [`Request::SignInAccount`](crate::Request::SignInAccount) completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingSignIn {
    /// The Sync server's address, as the daemon normalised it, such as
    /// `https://sync.example.com`.
    pub server: String,
    /// The address the code went to.
    pub email: String,
    /// Whether the address has no Account yet, so signing in makes one.
    pub new_account: bool,
    /// When the code stops working, in milliseconds since the Unix epoch.
    pub expires_at: i64,
}

/// An Account this Machine is signed in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountEntry {
    /// The Account.
    #[serde(with = "wire::id")]
    pub account: AccountId,
    /// The Sync server's address.
    pub server: String,
    /// The address the Account is known by.
    pub email: String,
    /// The Alias the user gave the Account on this Machine, shown in
    /// place of `email` (ADR 0100), or `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    /// Every Machine signed in to the Account, this one included, the
    /// earliest signed in first. What the server said the last time it
    /// answered, so it can be out of date while `problem` is set, and
    /// empty if it never answered.
    #[serde(default)]
    pub machines: Vec<AccountMachine>,
    /// Why the server couldn't be asked just now, in words a person can
    /// act on, or `None` when it answered.
    #[serde(default)]
    pub problem: Option<String>,
    /// How this Machine's log stands with the server, or `None` from a
    /// daemon that doesn't sync yet.
    #[serde(default)]
    pub sync: Option<SyncStatus>,
    /// Whether another of the Account's Machines, or the Sync server's
    /// operator, signed this Machine out (ADR 0097). Its Tasks, Projects
    /// and unsent changes stay here and don't sync until the user signs in
    /// again, which picks up where the Machine left off, or removes the
    /// Account from this Machine with
    /// [`Request::SignOutAccount`](crate::Request::SignOutAccount).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_out_elsewhere: bool,
}

/// Gives an Account an Alias on this Machine, or takes its Alias away
/// (ADR 0100), sent as
/// [`Request::SetAccountAlias`](crate::Request::SetAccountAlias). Fails
/// with [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
/// when this Machine isn't signed in to the Account, and with
/// [`FailureKind::Internal`](crate::FailureKind::Internal) when
/// `accounts.json` can't be written. Answered with
/// [`Response::Accounts`](crate::Response::Accounts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountAlias {
    /// The Account.
    #[serde(with = "wire::id")]
    pub account: AccountId,
    /// The Alias, which the daemon trims. `None` or a blank one takes the
    /// Alias away.
    #[serde(default)]
    pub alias: Option<String>,
}

/// How replicating the log through the Sync server is going (ADR 0065).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStatus {
    /// When this Machine last pushed and pulled everything, in
    /// milliseconds since the Unix epoch, or `None` if it never has.
    #[serde(default)]
    pub last_synced: Option<i64>,
    /// Why syncing is stuck, in words a person can act on, or `None` while
    /// it goes well.
    #[serde(default)]
    pub problem: Option<String>,
    /// How many of this Machine's events the server doesn't hold yet.
    #[serde(default)]
    pub unsent: u64,
}

/// One Machine signed in to the Account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountMachine {
    /// The Machine.
    #[serde(with = "wire::id")]
    pub id: MachineId,
    /// Its name: the host name it signed in with.
    pub name: String,
    /// Whether it is the Machine this daemon runs on.
    pub this: bool,
    /// When it signed in, in milliseconds since the Unix epoch.
    pub signed_in: i64,
    /// When the server last heard from it, in milliseconds since the Unix
    /// epoch.
    pub last_seen: i64,
}

/// The keys of one Account this Machine is signed in to (ADR 0098).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountKeyStatus {
    /// The Account.
    #[serde(with = "wire::id")]
    pub account: AccountId,
    /// The start of a hash of the Account's public key, in groups of four
    /// hex digits, for comparing with what a Collaborator sees. Empty while
    /// the Account is locked and its server gave no public key.
    pub fingerprint: String,
    /// Whether this Machine lacks the Account key: it signed in without the
    /// Recovery key, so it syncs nothing until
    /// [`Request::UnlockAccount`](crate::Request::UnlockAccount).
    pub locked: bool,
    /// A Recovery key waiting to be shown once: the one made with the
    /// Account, or by
    /// [`Request::NewRecoveryKey`](crate::Request::NewRecoveryKey). Shown
    /// until [`Request::RecoveryKeySeen`](crate::Request::RecoveryKeySeen),
    /// and kept in memory only: a daemon that restarts forgets it.
    #[serde(default)]
    pub recovery_key: Option<String>,
}

/// What a log or an error shows in place of a Recovery key.
const REDACTED: &str = "<redacted>";

impl std::fmt::Debug for AccountKeyStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountKeyStatus")
            .field("account", &self.account)
            .field("fingerprint", &self.fingerprint)
            .field("locked", &self.locked)
            .field(
                "recovery_key",
                &self.recovery_key.as_ref().map(|_| REDACTED),
            )
            .finish()
    }
}

/// One Account in a shared Task, by the fingerprint of its key (ADR 0098).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollaboratorKey {
    /// The Account.
    #[serde(with = "wire::id")]
    pub account: AccountId,
    /// The address it is known by.
    pub email: String,
    /// The start of a hash of its public key, in groups of four hex
    /// digits. Empty when no key is known for it.
    pub fingerprint: String,
    /// Whether the server now hands out another key for the Account than
    /// the one pinned when it was invited, or first seen here: the server
    /// may have swapped it.
    pub changed: bool,
}

/// A request about the keys of this Machine's Accounts (ADR 0098), sent as
/// [`Request::AccountKey`](crate::Request::AccountKey).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AccountKeyRequest {
    /// [`Request::SignInAccount`](crate::Request::SignInAccount) with the
    /// Recovery key of an Account that exists. When the key opens the
    /// Account key the server keeps, the Machine reads and syncs the
    /// Account at once. When it doesn't, the Machine is still signed in,
    /// but locked: it syncs nothing, [`AccountEntry::problem`] says the
    /// Recovery key is needed, and [`AccountKeyRequest::UnlockAccount`]
    /// takes it. `SignInAccount` signs in locked the same way. Fails as
    /// `SignInAccount` does, and with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// for a key that isn't one, before the code is used. Answered with
    /// [`Response::Accounts`](crate::Response::Accounts).
    SignInAccountWithKey {
        /// The six digits from the email.
        code: String,
        /// The Recovery key, as the user typed it: 32 letters and digits,
        /// in groups or not.
        recovery_key: String,
    },
    /// Opens the Account key the server keeps with `recovery_key` and
    /// starts syncing. Fails with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// when the key isn't one, or doesn't open the Account key. Answered
    /// with [`Response::AccountKeys`](crate::Response::AccountKeys).
    UnlockAccount {
        /// The Account.
        #[serde(with = "wire::id")]
        account: AccountId,
        /// The Recovery key, as the user typed it.
        recovery_key: String,
    },
    /// The keys of each Account this Machine is signed in to. Answered with
    /// [`Response::AccountKeys`](crate::Response::AccountKeys).
    AccountKeys,
    /// The user has seen, and kept, the Recovery key shown for `account`:
    /// the daemon forgets it, and it is never shown again. Answered with
    /// [`Response::AccountKeys`](crate::Response::AccountKeys).
    RecoveryKeySeen {
        /// The Account.
        #[serde(with = "wire::id")]
        account: AccountId,
    },
    /// Makes a new Recovery key for `account`, which replaces the old one on
    /// the server: from then on only the new one opens the Account key on a
    /// new Machine. It is shown once, as one made with the Account is.
    /// Fails with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// while the Account is locked here, and with
    /// [`FailureKind::SyncServer`](crate::FailureKind::SyncServer) when the
    /// server refuses or can't be reached. Answered with
    /// [`Response::AccountKeys`](crate::Response::AccountKeys).
    NewRecoveryKey {
        /// The Account.
        #[serde(with = "wire::id")]
        account: AccountId,
    },
}

impl std::fmt::Debug for AccountKeyRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SignInAccountWithKey { code, .. } => f
                .debug_struct("SignInAccountWithKey")
                .field("code", code)
                .field("recovery_key", &REDACTED)
                .finish(),
            Self::UnlockAccount { account, .. } => f
                .debug_struct("UnlockAccount")
                .field("account", account)
                .field("recovery_key", &REDACTED)
                .finish(),
            Self::AccountKeys => f.write_str("AccountKeys"),
            Self::RecoveryKeySeen { account } => f
                .debug_struct("RecoveryKeySeen")
                .field("account", account)
                .finish(),
            Self::NewRecoveryKey { account } => f
                .debug_struct("NewRecoveryKey")
                .field("account", account)
                .finish(),
        }
    }
}

/// The shared Task of
/// [`Request::CollaboratorKeys`](crate::Request::CollaboratorKeys).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedTask {
    /// The Task.
    #[serde(with = "wire::id")]
    pub task: TaskId,
}

#[cfg(test)]
mod redaction_tests {
    use super::{AccountKeyRequest, AccountKeyStatus};

    const KEY: &str = "ABCD-EFGH-JKLM-NPQR";

    #[test]
    fn a_recovery_key_never_shows_in_debug_output() {
        let account = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();
        let shown = [
            format!(
                "{:?}",
                AccountKeyRequest::SignInAccountWithKey {
                    code: "123456".to_owned(),
                    recovery_key: KEY.to_owned(),
                }
            ),
            format!(
                "{:?}",
                AccountKeyRequest::UnlockAccount {
                    account,
                    recovery_key: KEY.to_owned(),
                }
            ),
            format!(
                "{:?}",
                AccountKeyStatus {
                    account,
                    fingerprint: "3f9a".to_owned(),
                    locked: false,
                    recovery_key: Some(KEY.to_owned()),
                }
            ),
            format!(
                "{:#?}",
                crate::Request::AccountKey(AccountKeyRequest::UnlockAccount {
                    account,
                    recovery_key: KEY.to_owned(),
                })
            ),
        ];
        for text in shown {
            assert!(!text.contains(KEY), "{text}");
            assert!(text.contains("redacted"), "{text}");
        }
    }
}
