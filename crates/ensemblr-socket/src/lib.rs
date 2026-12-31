//! What Concierge's and Ensemblr's daemon sockets share (ADR 0204).
//!
//! Both daemons speak the same wire: length-prefixed JSON frames (ADR
//! 0012), requests answered under their id, and updates pushed under the
//! id of the request that opened a subscription. [`frame`] reads and
//! writes the frames. [`local`] owns instance claims and private Unix listeners.
//! [`server`] pumps daemon connections with protocol-specific dispatch and overflow
//! policy. [`Connection`] carries the client side after its handshake through
//! [`Protocol`]. Each app retains its protocol types and admission policy (ADR 0267).

#[cfg(feature = "test-support")]
pub mod fingerprint;
pub mod frame;

mod connection;

pub use connection::{CallError, Connection, Incoming, Protocol, Pulse};

pub mod local;
pub mod server;
pub mod tasks;
mod updates;

mod live;
mod watch;

/// Long enough that only a hang runs into it, however busy the machine.
#[cfg(test)]
pub(crate) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(60);

pub use live::{Live, Step, retry_from};
pub use watch::{Watch, WatchFeed};
