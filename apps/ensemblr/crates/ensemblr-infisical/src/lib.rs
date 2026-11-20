//! Ensemblr's Infisical client (phase 14, Builder A), written against
//! Infisical's public REST API (ADR 0103), never its CLI: Universal Auth
//! login (`POST /api/v1/auth/universal-auth/login`), the Secrets
//! Management projects with their environments (`GET /api/v1/projects`,
//! `/api/v1/workspace` on a 404), and the secrets of one scope with what it
//! imports (`GET /api/v4/secrets`, `/api/v3/secrets/raw` on a 404 for an
//! older self-hosted instance). Pull only: nothing is written to
//! Infisical. Also the three fields of a repository's `.infisical.json`
//! the daemon reads (`workspaceId`, `defaultEnvironment`, `domain`), which
//! it never writes.
//!
//! A mechanism only (ADR 0104): accounts, links, fallbacks and the
//! environment's layers are the daemon's. An `http://` instance is refused
//! except on loopback. No secret reaches an error, a `Debug` or a log line,
//! and no answer's body text reaches an [`Error`]. The client blocks: the
//! daemon runs it on its blocking pool, every call bounded by the client's
//! one deadline, the body included.

mod cli_config;
mod client;
mod site;

#[cfg(feature = "fake")]
pub mod fake;

pub use cli_config::{CLI_CONFIG, Detected, parse_cli_config};
pub use client::{AccessToken, Client, Environment, Project, Scope, Secrets};
pub use site::{EU_CLOUD, US_CLOUD, normalize};

/// Why a call to Infisical failed. No variant carries a value or a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum Error {
    /// The instance's address isn't one: not a URL, or `http://` off
    /// loopback.
    #[error("Infisical instances are reached over https:// only, except on this computer")]
    InsecureUrl,
    /// Infisical refused the Machine Identity, or its access token.
    #[error("Infisical refused the Machine Identity")]
    Unauthorized,
    /// The instance couldn't be reached, didn't answer in time, or failed.
    #[error("Infisical couldn't be reached")]
    Unreachable,
    /// The answer wasn't one Infisical gives.
    #[error("Infisical answered something unexpected")]
    Unexpected,
}
