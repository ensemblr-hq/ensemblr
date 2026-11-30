//! Drives the user's own `codex` through `codex app-server`, so a Task can
//! run on Codex as well as on Claude Code (THE-292).
//!
//! One long-lived `codex app-server` child per Task, spoken to in JSON-RPC
//! lines over stdio. App-server is marked experimental and drifts between
//! Codex releases, so nothing outside this crate reads its messages: a
//! [`CodexSession`] implements [`ensemblr_harness::Session`] and turns
//! Codex's threads, turns and items into the [`ensemblr_harness::Event`]s a
//! Claude Code session sends for the same thing. The daemon's Task actor
//! drives both alike.
//!
//! - [`Codex`] finds the user's `codex` the way their login shell would,
//!   reads its version and whether they're signed in, and starts `codex
//!   login` for them ([`Codex::sign_in`]). [`install`] installs it on macOS.
//! - [`CodexBackend`] starts a [`CodexSession`] through the same
//!   [`Wrapper`](ensemblr_harness::Wrapper), such as the OS sandbox, and
//!   reports its process groups to the same
//!   [`GroupLedger`](ensemblr_harness::GroupLedger) as `claude`'s.
//! - Commands arrive as `Bash` calls, file changes as one `Write`, `Edit`
//!   or deleting `Bash` call per file, MCP tools under
//!   [`mcp_tool_prefix`](ensemblr_harness::mcp_tool_prefix), Subagents as
//!   `Agent` calls, and `request_user_input` as Questions, so approval,
//!   Outputs and Subagents work on the names they already know.
//! - With [`SpawnSettings::gate_tool_calls`](ensemblr_harness::SpawnSettings::gate_tool_calls),
//!   each command first arrives as an
//!   [`Event::ToolGate`](ensemblr_harness::Event::ToolGate) from Codex's
//!   `PreToolUse` hook, before the user's own Codex rules can run it
//!   unasked (ADR 0169).
//!
//! Shapes were checked against codex-cli 0.163.0 in live recordings
//! (`tests/fixtures/`, redacted) and `codex app-server
//! generate-json-schema`. The approval reviewer fixtures also use the
//! generated schemas from 0.167.0 and 0.172.0. Codex 0.172.0 passed the
//! driver and Ensemblr daemon live recipes. The daemon warns outside
//! [`TESTED_VERSIONS`]. A live smoke test runs against the installed `codex` with
//! `CONCIERGE_LIVE_CODEX=1`; see `tests/live.rs`.

mod apps;
mod codex;
mod config;
mod gate;
mod install;
mod options;
mod rollouts;
mod session;
mod translate;
mod wire;

pub use codex::{Codex, OLDEST_SUPPORTED, SIGN_IN_TIMEOUT, TESTED_VERSIONS};
pub use install::{INSTALL_PLAN, install};
pub use rollouts::{
    Rollout, find_rollout, restored_rollout, rollout_path, rollouts_by_cwd, rollouts_by_thread,
    rollouts_for_cwd, sessions_directory,
};
pub use session::{CodexBackend, CodexSession, thread_not_found};
