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
pub const PROTOCOL_VERSION: u32 = 53;
