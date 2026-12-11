//! The first two messages on every connection, as Concierge has them
//! (Concierge ADR 0012).
//!
//! The client sends a [`Hello`] naming the protocol version it speaks, and
//! the daemon answers with a [`HelloReply`]: welcome, or rejected with a
//! reason. Everything after that depends on the version, but these two
//! never change shape, so any client and any daemon can at least tell each
//! other they don't match. Both sides give up on a handshake that takes
//! longer than [`HANDSHAKE_TIMEOUT`], so a client pointed at something
//! that isn't an Ensemblr daemon fails instead of hanging.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The version of the protocol this crate implements. Any change to a
/// message after the handshake changes it. The daemon accepts only a client
/// on the same version; both ship together (ADR 0105). A test holds it to
/// a fingerprint of the crate's code, recorded beside it in
/// `handshake/fingerprint.rs`, so a change to a message can't leave it
/// behind (ADR 0174).
pub const PROTOCOL_VERSION: u32 = 75;

/// How long either side waits for the other's half of the handshake.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// The [`HelloReply::Rejected`] reason for a client on another protocol
/// version.
pub const PROTOCOL_MISMATCH: &str = "protocol_mismatch";

/// The [`HelloReply::Rejected`] reason for a first message that isn't a
/// [`Hello`].
pub const NOT_A_CLIENT: &str = "not_a_client";

/// The [`HelloReply::Rejected`] reason for a client an agent started: its
/// environment carries the daemon's own agent mark (ADR 0237). Agents reach
/// Ensemblr through its control tools, never through its socket.
pub const AGENT_PROCESS: &str = "agent_process";

/// The client's opening message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The protocol version the client speaks.
    pub protocol: u32,
    /// Who the client is, for the daemon's log: `ensemblr-cli 0.1.0`, say.
    pub client: String,
    /// Whether the local desktop client can open a first-launch cutover review.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub offer_cutover_review: bool,
}

/// The daemon's answer to a [`Hello`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum HelloReply {
    /// The daemon speaks the client's version; requests can follow.
    Welcome {
        /// The protocol version, the same as the client's.
        protocol: u32,
        /// The daemon's own version (`0.1.0`), for the client's log.
        daemon: String,
        /// The eligible desktop connection can open the legacy cutover review.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        cutover_review_pending: bool,
    },
    /// The daemon won't talk to this client. It closes the connection after
    /// sending this.
    Rejected {
        /// The protocol version the daemon speaks.
        protocol: u32,
        /// Why, as a code word such as [`PROTOCOL_MISMATCH`], never a
        /// sentence (ADR 0115). A `String`, so a code added later never
        /// breaks an older client's decoder.
        reason: String,
    },
}

impl Hello {
    /// A hello for this crate's [`PROTOCOL_VERSION`].
    #[must_use]
    pub fn new(client: impl Into<String>) -> Self {
        Self {
            protocol: PROTOCOL_VERSION,
            client: client.into(),
            offer_cutover_review: false,
        }
    }
}

#[cfg(test)]
mod fingerprint;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Hello, HelloReply, PROTOCOL_MISMATCH};

    // These shapes are frozen: a client and a daemon of any two versions
    // must still read each other's handshake.

    #[test]
    fn the_hello_keeps_its_shape() {
        let hello = Hello {
            protocol: 7,
            client: "ensemblr-cli 0.1.0".to_owned(),
            offer_cutover_review: false,
        };

        assert_eq!(
            serde_json::to_value(&hello).unwrap(),
            json!({"protocol": 7, "client": "ensemblr-cli 0.1.0"})
        );
    }

    #[test]
    fn the_replies_keep_their_shape() {
        let welcome = HelloReply::Welcome {
            protocol: 7,
            daemon: "0.1.0".to_owned(),
            cutover_review_pending: false,
        };
        let rejected = HelloReply::Rejected {
            protocol: 8,
            reason: PROTOCOL_MISMATCH.to_owned(),
        };

        assert_eq!(
            serde_json::to_value(&welcome).unwrap(),
            json!({"outcome": "welcome", "protocol": 7, "daemon": "0.1.0"})
        );
        assert_eq!(
            serde_json::to_value(&rejected).unwrap(),
            json!({"outcome": "rejected", "protocol": 8, "reason": "protocol_mismatch"})
        );
    }

    #[test]
    fn a_hello_with_fields_from_a_later_version_still_reads() {
        let hello: Hello = serde_json::from_value(
            json!({"protocol": 10, "client": "future", "capabilities": ["x"]}),
        )
        .unwrap();

        assert_eq!(hello.protocol, 10);
    }

    #[test]
    fn a_rejection_with_a_reason_from_a_later_version_still_reads() {
        let reply: HelloReply = serde_json::from_value(
            json!({"outcome": "rejected", "protocol": 9, "reason": "a_code_from_later"}),
        )
        .unwrap();

        assert!(matches!(reply, HelloReply::Rejected { protocol: 9, .. }));
    }
}
