//! This Machine's Accounts on Sync servers, as Settings' Account section
//! and `concierge account` show them (ADR 0065, 0070, 0097).

use concierge_core::{AccountId, MachineId};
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
