//! The replicated log's way through the server (ADR 0011, 0065).

use std::time::Duration;

use ensemblr_base::{AccountId, EmailAddress, MachineId};
use ensemblr_event::BlobHash;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Stores events: `POST` an [`EventBatch`], answered with [`EventsStored`].
pub const EVENTS_PATH: &str = "/v1/events";
/// Fetches events: `POST` a [`PullRequest`], answered with [`Pulled`].
pub const PULL_PATH: &str = "/v1/events/pull";

/// How far ahead of its own clock the server accepts an event's stamp. It
/// refuses a batch with an event stamped later than that
/// ([`ErrorKind::ClockAhead`](super::ErrorKind::ClockAhead)).
pub const MAX_CLOCK_AHEAD: Duration = Duration::from_secs(60);

/// The most bytes the server reads from the body of one [`EventBatch`].
pub const MAX_EVENTS_BODY: usize = 32 * 1024 * 1024;

/// The most events the server answers one [`PullRequest`] with.
pub const MAX_PULL_EVENTS: usize = 1000;

/// The most bytes of an event's [`WireEvent::key`].
pub const MAX_KEY_BYTES: usize = 256;

/// The most keys one event's [`WireEvent::sealed`] holds: one for each Account
/// that stays in a Task, times the epochs an invitation brings.
pub const MAX_SEALED_KEYS: usize = 256;

/// The most bytes of one sealed key's text in [`WireEvent::sealed`]. A sealed
/// key is 80 bytes, 108 characters of base64.
pub const MAX_SEALED_KEY_BYTES: usize = 256;

/// The most blobs one event names in [`WireEvent::blobs`].
pub const MAX_EVENT_BLOBS: usize = 4096;

/// The most blobs the events of one [`EventBatch`] name together.
pub const MAX_BATCH_BLOBS: usize = 50_000;

/// An event as the wire carries it: an envelope the server reads and a
/// payload it can't (ADR 0098).
///
/// The server decides what to keep, whom to pass an event to and what to
/// remove from these fields alone. The event's group and kind, and
/// everything else about what happened, are in [`WireEvent::payload`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireEvent {
    /// The Machine that wrote the event.
    #[serde(with = "super::id")]
    pub machine: MachineId,
    /// The event's number among the events that Machine wrote.
    pub sequence: u64,
    /// When it was written, as a packed [`Hlc`](ensemblr_event::Hlc).
    pub hlc: i64,
    /// The Task it belongs to, if it belongs to one. The server needs it to
    /// pass a shared Task's events on and to forget a Task's events.
    #[serde(
        default,
        with = "super::opt_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub task: Option<Uuid>,
    /// The thing the event is about: its Task's id, its Project's, its
    /// Automation's (a Run's events use their Automation's), or for a Skill
    /// an id only the Account can tell the name from. The server removes a
    /// moved thing for good by it ([`REMOVALS_PATH`](super::REMOVALS_PATH))
    /// without learning what it is. `None` for an event about nothing that
    /// can be removed, or one this version can't read.
    #[serde(
        default,
        with = "super::opt_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub scope: Option<Uuid>,
    /// Which key encrypts [`WireEvent::payload`], as the Machines of the
    /// Account name it. Opaque to the server, which stores and returns it.
    pub key: String,
    /// Whether the event is its Task's `Created`. The Account that holds it
    /// started the Task, and only that Account may invite into it or remove
    /// it (ADR 0086).
    #[serde(default, skip_serializing_if = "is_false")]
    pub starts_task: bool,
    /// The Account the event invites into its Task, if it is a
    /// `CollaboratorInvited`.
    #[serde(
        default,
        with = "super::opt_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub invites: Option<AccountId>,
    /// The Account the event removes from its Task, if it is a
    /// `CollaboratorRemoved`.
    #[serde(
        default,
        with = "super::opt_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub removes: Option<AccountId>,
    /// Keys of the event's Task, each sealed to one Account's public key.
    /// The server keeps them and hands them on untouched, to the Accounts
    /// that read the event.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sealed: Vec<SealedKeyFor>,
    /// The blobs the event names, so the server can let a Collaborator fetch
    /// them and delete the ones nothing names any more (ADR 0074).
    #[serde(default, with = "super::texts", skip_serializing_if = "Vec::is_empty")]
    pub blobs: Vec<BlobHash>,
    /// Whether the event was removed for good (ADR 0079): its payload is
    /// empty then, and so are its blobs. The server answers with this set
    /// for an event it replaced with a tombstone too.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tombstone: bool,
    /// Whether a move copied the event into the Account (ADR 0097, 0133).
    /// A Task or other thing the Account removed for good comes back with
    /// the first such event about it: the server takes it and those after
    /// it, and from then on its removal reaches only the events it held
    /// before ([`Removed::through`]).
    #[serde(default, skip_serializing_if = "is_false")]
    pub moved_in: bool,
    /// The event's bytes, in standard base64, encrypted under
    /// [`WireEvent::key`]. Empty for a tombstone. The server counts the
    /// decoded bytes against its limits.
    pub payload: String,
}

/// A key sealed to an Account, as an invitation carries it (ADR 0098).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedKeyFor {
    /// The Account that can open it.
    #[serde(with = "super::id")]
    pub account: AccountId,
    /// The epoch of the Task's key it holds.
    pub epoch: u32,
    /// The sealed key, in standard base64.
    pub key: String,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` hands the value over by reference"
)]
const fn is_false(flag: &bool) -> bool {
    !*flag
}

/// Events a Machine pushes: only its own, in sequence order with none twice,
/// starting where the server's copy of that Machine ends. The server refuses
/// a batch with another Machine's events in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventBatch {
    /// The pushing Machine's own events.
    pub events: Vec<WireEvent>,
}

/// The server holds the batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventsStored {
    /// The highest of the pushing Machine's own sequence numbers the
    /// server now holds.
    pub held: u64,
}

/// How much of one Machine's log the asking Machine holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// The Machine that wrote the events.
    #[serde(with = "super::id")]
    pub machine: MachineId,
    /// The highest sequence number of its events the asking Machine holds.
    pub sequence: u64,
}

/// Asks for the events the asking Machine lacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequest {
    /// What the asking Machine holds, one number per Machine. A Machine
    /// left out holds none of its events. Only the Account's own Machines
    /// count; another Account's are left to the server's cursors.
    pub holds: Vec<Held>,
    /// The [`Pulled::shared_through`] of the last answer whose
    /// [`Pulled::shared`] events this Machine stored, if it stored any since
    /// it last said so. The server moves its cursors for this Machine up to
    /// it (ADR 0086). A Machine that forgets it, as a daemon that restarts
    /// does, is sent those events again, which it already holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_applied: Option<u64>,
    /// The [`Pulled::removed_through`] of the last answer whose
    /// [`Pulled::removed`] this Machine applied, or `None` for none yet:
    /// the server lists only the removals after it (ADR 0095).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_after: Option<u64>,
}

/// Events the asking Machine lacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pulled {
    /// The events of the Account's other Machines, each Machine's in
    /// sequence order. With [`Pulled::shared`], at most
    /// [`MAX_PULL_EVENTS`].
    pub events: Vec<WireEvent>,
    /// Whether the server holds more: ask again with what you hold now.
    pub more: bool,
    /// The highest sequence number of the asking Machine's own events the
    /// server holds.
    pub yours: u64,
    /// Events another Account's Machines wrote in a Task shared with this
    /// Account (ADR 0066, 0086), in the order the server took them. Each
    /// Machine's numbers have gaps: it wrote other events, in Tasks this
    /// Account doesn't share.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<SharedEvent>,
    /// How far the server's cursors for this Machine may move once it has
    /// stored [`Pulled::shared`]: send it back as
    /// [`PullRequest::shared_applied`]. `None` when nothing is shared with
    /// this Account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_through: Option<u64>,
    /// The scopes removed from the server for good since
    /// [`PullRequest::removed_after`], in the order they were removed
    /// (ADR 0079, 0095, 0097). A Task's scope is its id. Apply them after
    /// [`Pulled::events`] and [`Pulled::shared`]: tombstone each one's
    /// events here and delete its files. A Machine that reads
    /// [`Pulled::removals`] applies those instead.
    #[serde(default, with = "super::texts", skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<Uuid>,
    /// The same removals as [`Pulled::removed`], in the same order, each
    /// with how far it reaches (ADR 0133). Empty from a server that
    /// doesn't send them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removals: Vec<Removed>,
    /// The number of the last removal in [`Pulled::removed`], to send back
    /// as [`PullRequest::removed_after`] once they are applied. `None` when
    /// the answer lists none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_through: Option<u64>,
}

/// A scope removed from the server for good, and how far the removal
/// reaches (ADR 0133).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removed {
    /// The scope ([`WireEvent::scope`]); a Task's is its id.
    #[serde(with = "super::id")]
    pub scope: Uuid,
    /// `None` while the thing stays removed: the removal takes every event
    /// about it, and the ones that come later. Once a move brought it back
    /// ([`WireEvent::moved_in`]), each Machine's highest sequence number
    /// among the events about it the server held then: the removal takes
    /// only those, and a Machine it doesn't name wrote none of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<Vec<Held>>,
}

/// An event another Account's Machine wrote in a Task this Account shares,
/// with the Account that wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedEvent {
    /// The event.
    pub event: WireEvent,
    /// The Account its Machine is signed in to.
    #[serde(with = "super::id")]
    pub account: AccountId,
    /// That Account's email address.
    #[serde(with = "super::email")]
    pub email: EmailAddress,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use uuid::Uuid;

    use super::{PullRequest, Pulled};

    const TASK: &str = "00000000-0000-0000-0000-000000000001";

    #[test]
    fn a_pull_names_the_last_removal_it_applied_and_the_answer_lists_the_removals_since() {
        let request = PullRequest {
            holds: Vec::new(),
            shared_applied: None,
            removed_after: Some(4),
        };
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({ "holds": [], "removed_after": 4 })
        );

        let pulled: Pulled = serde_json::from_value(json!({
            "events": [], "more": false, "yours": 0,
            "removed": [TASK], "removed_through": 5,
        }))
        .unwrap();
        assert_eq!(pulled.removed, vec![TASK.parse::<Uuid>().unwrap()]);
        assert_eq!(pulled.removed_through, Some(5));
    }

    #[test]
    fn an_answer_from_a_server_before_removals_lists_none() {
        let pulled: Pulled =
            serde_json::from_value(json!({ "events": [], "more": false, "yours": 0 })).unwrap();

        assert_eq!(pulled.removed, Vec::<Uuid>::new());
        assert_eq!(pulled.removed_through, None);
    }
}
