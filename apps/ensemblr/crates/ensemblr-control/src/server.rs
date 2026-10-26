//! The loopback server (phase 12's §3.2–3.4, ADR 0111; Builder A):
//! `POST /invoke`, `POST /mcp` (stateless streamable HTTP, SSE for the
//! blocking ops), `GET /health`; the Host and Origin guards, bearer auth on
//! every route, the 1 MB body cap, 512 connections, the dispatch deadline.
//! It answers through a [`crate::dispatch::Dispatch`].

use std::time::Duration;

/// What the server runs with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// A non-blocking op's deadline (`app.agentControl.dispatchTimeoutMs`).
    pub deadline: Duration,
    /// How often a blocking op's SSE stream sends progress or a keepalive.
    pub heartbeat: Duration,
    /// The most connections open at once.
    pub connections: usize,
    /// The largest body, in bytes.
    pub body_limit: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            deadline: Duration::from_secs(120),
            heartbeat: Duration::from_secs(20),
            connections: 512,
            body_limit: 1_000_000,
        }
    }
}
