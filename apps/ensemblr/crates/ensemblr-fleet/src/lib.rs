//! The Fleet's connection (ADR 0192): the cleartext preamble, the
//! `Noise_IK_25519_ChaChaPoly_BLAKE2s` handshake, the adapter that carries
//! ADR 0105's protocol through Noise transport messages, and the merge of a
//! Fleet's list.
//!
//! No I/O beyond the stream it is given. The daemon owns the listener, the
//! keyring and the store.
//!
//! # On the wire
//!
//! 1. Preamble, caller to Environment: [`MAGIC`] and the [`WIRE_VERSION`] as a
//!    big-endian `u16`. A responder that speaks another version answers
//!    `0x0000` and its own `u16`, then closes: a Noise message is never
//!    empty, so the answer can't be mistaken for one.
//! 2. Message 1, caller to Environment: a `u16` length and IK's
//!    `-> e, es, s, ss` with an empty payload. The Noise prologue is the
//!    preamble followed by the Channel's name, so a Release Machine never
//!    completes a handshake with a Dev one. The responder looks the caller's
//!    key up and, when it isn't admitted, closes without writing a byte.
//! 3. Message 2, Environment to caller: a `u16` length and
//!    `<- e, ee, se`, empty payload.
//! 4. Transport: each message a `u16` length (1-65535) and its ciphertext,
//!    each direction with its own nonce counter from 0.

mod error;
mod handshake;
mod key;
mod list;
mod stream;

use std::time::Duration;

pub use error::FleetError;
pub use handshake::{accept, connect};
#[cfg(feature = "test-support")]
pub use handshake::{accept_with_version, connect_with_version};
pub use key::MachineSecret;
pub use list::{admits, merge, remove};
pub use stream::{FleetReader, FleetStream, FleetWriter};

/// The first bytes of every Fleet connection.
pub const MAGIC: &[u8; 14] = b"ensemblr-fleet";
/// The Fleet's wire version; a change of cipher or pattern raises it.
pub const WIRE_VERSION: u16 = 1;
/// The Noise pattern, with its cipher suite.
pub const PATTERN: &str = "Noise_IK_25519_ChaChaPoly_BLAKE2s";
/// The longest a responder spends on the whole handshake.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest a responder waits for the preamble and the first message: a
/// member sends both at once, so a caller that doesn't is holding a slot.
pub const FIRST_BYTES_TIMEOUT: Duration = Duration::from_secs(2);
/// The most plaintext in one transport message: 65535 less the 16-byte tag.
pub const PLAINTEXT_MOST: usize = 65_519;
