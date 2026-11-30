//! The first two messages on every connection.
//!
//! The client sends a [`Hello`] naming the protocol version it speaks, and
//! the daemon answers with a [`HelloReply`]: welcome, or rejected with the
//! reason. Everything after that depends on the version, but these two
//! never change shape, so any client and any daemon can at least tell each
//! other they don't match. Both sides give up on a handshake that takes
//! longer than [`HANDSHAKE_TIMEOUT`], so a client pointed at something
//! that isn't a Concierge daemon fails instead of hanging.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The version of the protocol this crate implements. Any change to a
/// message after the handshake changes it. The daemon accepts only a client
/// on the same version; both ship together (ADR 0003). A test holds it to
/// a fingerprint of the crate's code, recorded beside it in
/// `handshake/fingerprint.rs`, so a change to a message can't leave it
/// behind (as ADR 0174 does for Ensemblr's).
pub const PROTOCOL_VERSION: u32 = 51;

/// How long either side waits for the other's half of the handshake.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// The client's opening message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The protocol version the client speaks.
    pub protocol: u32,
    /// Who the client is, for the daemon's log: `concierge-cli 0.1.0`, say.
    pub client: String,
}

/// The daemon's answer to a [`Hello`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum HelloReply {
    /// The daemon speaks the client's version; requests can follow.
    Welcome {
        /// The protocol version, the same as the client's.
        protocol: u32,
        /// The daemon's own version (`0.1.0`), for the client's log and its
        /// skew check: a client newer or older than the running daemon says
        /// so, because the protocol matching doesn't make the two the same
        /// build (ADR 0025).
        daemon: String,
    },
    /// The daemon won't talk to this client. It closes the connection after
    /// sending this.
    Rejected {
        /// The protocol version the daemon speaks.
        protocol: u32,
        /// Why, in words a person can act on.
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
        }
    }
}

#[cfg(test)]
mod fingerprint;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Hello, HelloReply};

    // These shapes are frozen: a client and a daemon of any two versions
    // must still read each other's handshake.

    #[test]
    fn the_hello_keeps_its_shape() {
        let hello = Hello {
            protocol: 7,
            client: "concierge-cli 0.1.0".to_owned(),
        };

        assert_eq!(
            serde_json::to_value(&hello).unwrap(),
            json!({"protocol": 7, "client": "concierge-cli 0.1.0"})
        );
    }

    #[test]
    fn the_replies_keep_their_shape() {
        let welcome = HelloReply::Welcome {
            protocol: 7,
            daemon: "0.1.0".to_owned(),
        };
        let rejected = HelloReply::Rejected {
            protocol: 8,
            reason: "upgrade".to_owned(),
        };
        let cases = [
            (
                welcome,
                json!({"outcome": "welcome", "protocol": 7, "daemon": "0.1.0"}),
            ),
            (
                rejected,
                json!({"outcome": "rejected", "protocol": 8, "reason": "upgrade"}),
            ),
        ];
        for (reply, expected) in cases {
            assert_eq!(serde_json::to_value(reply).unwrap(), expected);
        }
    }

    #[test]
    fn a_hello_with_fields_from_a_later_version_still_reads() {
        let hello: Hello = serde_json::from_value(
            json!({"protocol": 10, "client": "future", "capabilities": ["x"]}),
        )
        .unwrap();

        assert_eq!(hello.protocol, 10);
    }
}
