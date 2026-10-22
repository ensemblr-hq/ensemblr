//! The replicated log's way through the server (ADR 0011, 0065).

use std::fmt;
use std::time::Duration;

use concierge_core::{AccountId, EmailAddress, MachineId, TaskId};
use concierge_event::{EventId, Hlc, Replicated};
use serde::{Deserialize, Serialize};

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

/// An event as the wire carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireEvent {
    /// The Machine that wrote the event.
    #[serde(with = "super::id")]
    pub machine: MachineId,
    /// The event's number among the events that Machine wrote.
    pub sequence: u64,
    /// When it was written, as a packed [`Hlc`].
    pub hlc: i64,
    /// The Task it belongs to, if it belongs to one. The server needs it to
    /// forget a Task's events.
    #[serde(
        default,
        with = "super::opt_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub task: Option<TaskId>,
    /// The event's JSON exactly as the log holds it.
    pub payload: String,
}

impl From<&Replicated> for WireEvent {
    fn from(event: &Replicated) -> Self {
        Self {
            machine: event.id.machine,
            sequence: event.id.sequence,
            hlc: event.at.to_packed(),
            task: event.task,
            payload: event.payload.clone(),
        }
    }
}

/// A [`WireEvent`] stamped with a negative clock reading, which no Machine
/// writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NegativeHlc(pub i64);

impl fmt::Display for NegativeHlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} isn't a clock reading", self.0)
    }
}

impl std::error::Error for NegativeHlc {}

impl TryFrom<WireEvent> for Replicated {
    type Error = NegativeHlc;

    fn try_from(event: WireEvent) -> Result<Self, NegativeHlc> {
        let at = Hlc::from_packed(event.hlc).ok_or(NegativeHlc(event.hlc))?;
        Ok(Self {
            id: EventId {
                machine: event.machine,
                sequence: event.sequence,
            },
            at,
            task: event.task,
            payload: event.payload,
        })
    }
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
    /// The Tasks removed from the server for good since
    /// [`PullRequest::removed_after`], in the order they were removed
    /// (ADR 0079, 0095). Apply them after [`Pulled::events`] and
    /// [`Pulled::shared`]: tombstone each one's events here and delete its
    /// files.
    #[serde(default, with = "super::texts", skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<TaskId>,
    /// The number of the last removal in [`Pulled::removed`], to send back
    /// as [`PullRequest::removed_after`] once they are applied. `None` when
    /// the answer lists none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_through: Option<u64>,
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
        assert_eq!(pulled.removed, vec![TASK.parse().unwrap()]);
        assert_eq!(pulled.removed_through, Some(5));
    }

    #[test]
    fn an_answer_from_a_server_before_removals_lists_none() {
        let pulled: Pulled =
            serde_json::from_value(json!({ "events": [], "more": false, "yours": 0 })).unwrap();

        assert_eq!(pulled.removed, Vec::<concierge_core::TaskId>::new());
        assert_eq!(pulled.removed_through, None);
    }
}
