//! The Account's keys on the server, and removing things from it for good
//! (ADR 0097, 0098).
//!
//! The server only stores these and hands them out. It can't open the
//! wrapped key, and a public key tells it nothing it could read with.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Replaces the Account's wrapped key: `PUT` a [`AccountKeyReplacement`],
/// answered `204 No Content`. A Machine does it after making a new Recovery
/// key; the old one stops opening anything the Machines fetch from then on.
pub const ACCOUNT_KEY_PATH: &str = "/v1/account/key";

/// Removes things from the server for good: `POST` [`ScopeRemovals`],
/// answered `204 No Content`. For what moved to another Account that isn't
/// a Task; a Task goes through
/// [`TASKS_PATH`](super::TASKS_PATH), whose sharing rules apply to it.
pub const REMOVALS_PATH: &str = "/v1/removals";

/// The most scopes one [`ScopeRemovals`] names.
pub const MAX_REMOVED_SCOPES: usize = 10_000;

/// What the Machine that makes an Account sends the server to keep for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewAccountKeys {
    /// The Account key, wrapped with the Recovery key, in standard base64.
    pub wrapped_key: String,
    /// The Account's public key for Collaborators, in standard base64.
    pub public_key: String,
}

/// A new wrapped Account key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountKeyReplacement {
    /// The Account key, wrapped with the new Recovery key, in standard
    /// base64.
    pub wrapped_key: String,
    /// The Account's public key for Collaborators, in standard base64. The
    /// server keeps it only when the Account has none yet, as one made
    /// before Machines sent keys; a public key it has already handed out
    /// never changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_key: Option<String>,
}

/// The things the asking Account removes from the server for good: its
/// events with these scopes become tombstones, later ones come in as
/// tombstones, and the Account's Machines hear of it in their next pull
/// ([`Pulled::removed`](super::Pulled::removed)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopeRemovals {
    /// The scopes ([`WireEvent::scope`](super::WireEvent::scope)).
    #[serde(with = "super::texts")]
    pub scopes: Vec<Uuid>,
}
