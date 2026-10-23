//! Between the daemon and its Sync server (ADR 0065, ADR 0070).
//!
//! [`wire`] holds what goes over the network: JSON bodies for the server's
//! HTTP API under `/v1/`, and the messages it pushes down each Machine's
//! WebSocket. `concierge-server` and the daemon both build on them, so the
//! API has one definition. `concierge-protocol` stays between the daemon and
//! its own clients.
//!
//! With the `client` feature, the crate also holds the daemon's client for
//! that API. The server leaves the feature off and gets the types alone.

#[cfg(feature = "client")]
pub mod client;
pub mod wire;
