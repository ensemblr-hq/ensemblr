//! Drives the user's own `claude` CLI over stream-json (ADR 0001).
//!
//! One long-lived `claude -p --input-format stream-json --output-format
//! stream-json` child per Task. The control protocol is reverse-read from the
//! TypeScript SDK and drifts between CLI releases, so it stays behind a small
//! backend trait and nothing outside this crate parses its messages.
//!
//! - [`Cli`] finds the user's `claude` the way their login shell would,
//!   reads its version and whether they're logged in ([`AuthStatus`]), and
//!   starts `claude auth login` for them ([`SignIn`], or
//!   [`Cli::sign_in_run_for`] for the
//!   [`ChildRun`](ensemblr_harness::ChildRun) an [`install`] returns too).
//! - [`CliBackend`] is the [`Backend`](ensemblr_harness::Backend) over the
//!   CLI, and [`CliSession`] its [`Session`](ensemblr_harness::Session).
//!   A session writes the control protocol's requests, reads `claude`'s
//!   stdout into [`Event`](ensemblr_harness::Event)s, and follows the
//!   models, slash commands and MCP servers Claude Code reports.
//! - [`WarmSpare`] keeps one process started ahead of time for the next
//!   Chat.
//!
//! The event model, the backend and session traits, the settings a process
//! starts with and the process plumbing are not Claude Code's alone, so they
//! live in `ensemblr-harness`, which `ensemblr-codex` and `ensemblr-pi` share.
//!
//! Message shapes were checked against Claude Code 2.1.292 in live
//! recordings (`tests/fixtures/`), the TypeScript Agent SDK 0.3.293 (built
//! against 2.1.293) and `claude-agent-sdk-rs` 0.6.4. Claude Code 2.1.358
//! passed the driver and Ensemblr daemon live recipes. The daemon warns
//! outside [`TESTED_VERSIONS`]. A live smoke test runs against
//! the installed CLI with `CONCIERGE_LIVE_CLAUDE=1`; see `tests/live.rs`.

mod auth;
mod cli;
mod command;
mod compact_window;
mod control;
mod incoming;
mod install;
mod mcp_status;
mod memory;
mod outgoing;
mod session;
mod shell;
mod sign_in;
mod spare;
mod tracker;
mod version;

pub use auth::{Account, AuthMethod, AuthStatus};
pub use cli::{Build, Cli};
pub use control::skill_command;
pub use install::{INSTALL_PLAN, install};
pub use session::{CliBackend, CliSession, resume_refused, session_not_found};
pub use sign_in::{SignIn, SignInEnd, SignInMethod, sign_in_end};
pub use spare::WarmSpare;
pub use version::{OLDEST_SUPPORTED, TESTED_VERSIONS, is_outdated, is_tested};

pub use memory::turn_memory_off;
