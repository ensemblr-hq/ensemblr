//! The Fleet's connection and list, over `tokio::io::duplex`.

#![expect(
    clippy::expect_used,
    reason = "a test fails by panicking, helpers included"
)]

mod automations;
mod common;
mod handshake;
mod key;
mod list;
mod stream;
