//! What Concierge's and Ensemblr's daemon sockets share (ADR 0204).
//!
//! Both daemons speak the same wire: length-prefixed JSON frames (ADR
//! 0012), requests answered under their id, and updates pushed under the
//! id of the request that opened a subscription. [`frame`] reads and
//! writes the frames. [`Connection`] is a client's side of one connection
//! once its handshake is done, generic over a protocol's types through
//! [`Protocol`]. Each app's protocol crate re-exports [`frame`] as its
//! own, and each app's client dials, shakes hands and maps errors itself.

pub mod frame;

mod connection;

pub use connection::{CallError, Connection, Incoming, Protocol};
