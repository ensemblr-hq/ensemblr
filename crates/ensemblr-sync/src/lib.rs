//! Between the daemon and its Sync server (ADR 0065, ADR 0070).
//!
//! [`wire`] holds what goes over the network: JSON bodies for the server's
//! HTTP API under `/v1/`, and the messages it pushes down each Machine's
//! WebSocket. The server (`ensemblr-server`) and each app's daemon build on
//! them, so the API has one definition. Each app's own protocol stays
//! between its daemon and its clients.
//!
//! With the `client` feature, the crate also holds a daemon's client for
//! that API. The server leaves the feature off and gets the types alone.
//! With the `files` feature, it holds the file mechanics both daemons use
//! to move a Harness's transcript and a folder of files through blobs
//! (phase 16).
//!
//! [`html`] holds the escape both the Published copy's page and the
//! server's pages around it write their HTML with.

#[cfg(feature = "client")]
pub mod client;
#[cfg(feature = "files")]
pub mod files;
pub mod html;
pub mod wire;
