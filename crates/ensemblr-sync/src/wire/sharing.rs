//! Tasks shared between Accounts on one server (ADR 0066, 0086).
//!
//! Who shares a Task is in the log: the Account that started it writes
//! `CollaboratorInvited` and `CollaboratorRemoved` events, and the server
//! starts or stops passing the Task to the Collaborator's Machines when it
//! stores them. These requests only find the Account to invite, and carry
//! what nobody keeps: who is typing.

use std::time::Duration;

use ensemblr_base::{AccountId, EmailAddress};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Finds an Account on this server by its email address: `POST` a
/// [`FindAccount`], answered with an [`AccountInfo`](super::AccountInfo),
/// or [`NotFound`](super::ErrorKind::NotFound) when no Account has it.
pub const FIND_ACCOUNT_PATH: &str = "/v1/accounts/find";

/// The Accounts on this server by id: `GET /v1/accounts/{id}/key`, as
/// [`account_key_path`] builds it, answers the
/// [`AccountInfo`](super::AccountInfo) of that Account, its public key
/// included, or [`NotFound`](super::ErrorKind::NotFound). A Machine asks
/// for the key of the Account that sealed it a Task key, to open the key
/// only as that Account's (ADR 0098).
pub const ACCOUNTS_PATH: &str = "/v1/accounts";

/// The path of the public key of the Account `account`.
#[must_use]
pub fn account_key_path(account: AccountId) -> String {
    format!("{ACCOUNTS_PATH}/{account}/key")
}

/// Says that this Machine's user is typing in a Task, or stopped: `POST` a
/// [`Typing`] to `/v1/typing/{task}`, as [`typing_path`] builds it,
/// answered `204 No Content`. The server pushes it to the Machines of the
/// Task's other Accounts as [`Push::Typing`](super::Push::Typing), and
/// keeps nothing. [`NotFound`](super::ErrorKind::NotFound) when the Task
/// isn't shared with the asking Account.
pub const TYPING_PATH: &str = "/v1/typing";

/// How often a Machine says again that its user is still typing.
pub const TYPING_EVERY: Duration = Duration::from_secs(3);

/// How long a Machine shows someone as typing after it last heard so. A
/// Machine that stops saying so, because it went away, stops showing after
/// this.
pub const TYPING_EXPIRES: Duration = Duration::from_secs(8);

/// The path that says whether this Machine's user is typing in `task`.
#[must_use]
pub fn typing_path(task: Uuid) -> String {
    format!("{TYPING_PATH}/{task}")
}

/// Asks for the Account with this email address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindAccount {
    /// The address.
    #[serde(with = "super::email")]
    pub email: EmailAddress,
}

/// Whether this Machine's user is typing in a Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Typing {
    /// `true` while they type, `false` once they stopped or sent it.
    pub typing: bool,
}
