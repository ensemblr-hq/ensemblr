//! Drives the user's own `pi` through `pi --mode rpc`, so a Task can run on
//! Pi and reach every model provider Pi does (ADR 0089).
//!
//! One long-lived `pi --mode rpc` child per Task, spoken to in JSON lines
//! over stdio. Nothing outside this crate reads Pi's records: a
//! [`PiSession`] implements [`ensemblr_harness::Session`] and turns Pi's
//! runs, messages and tool executions into the
//! [`ensemblr_harness::Event`]s a Claude Code session sends for the same
//! thing. The daemon's Task actor drives it as it drives the others.
//!
//! - [`Pi`] finds the user's `pi` the way their login shell would, and
//!   reads its version and its home.
//! - [`PiBackend`] starts a [`PiSession`] through the same
//!   [`Wrapper`](ensemblr_harness::Wrapper), such as the OS sandbox, and
//!   reports its process groups to the same
//!   [`GroupLedger`](ensemblr_harness::GroupLedger) as `claude`'s.
//! - Pi runs tool calls without asking, so every session loads
//!   [`EXTENSION`], Concierge's own Pi extension, with `-e`. It asks before
//!   each call, and asks Questions, through RPC `input` dialogs this crate
//!   answers as permission requests and [`QuestionRequest`]s.
//! - Pi's tools arrive under the names the daemon knows (`read` as `Read`,
//!   `edit` as `MultiEdit`, `bash` as `Bash`…), with paths made absolute,
//!   and MCP tools under [`mcp_tool_prefix`](ensemblr_harness::mcp_tool_prefix).
//! - A Pi session's file lives in a directory of its own under Pi's home
//!   ([`session_directory`]), under the id Concierge picks.
//!
//! Shapes were checked against Pi 1.3.0 in live recordings
//! (`tests/fixtures/`, redacted) and its RPC documentation. Pi 1.7.0
//! passed both apps' live recipes using a scripted local model.
//! [`TESTED_VERSIONS`] is the range the daemon warns outside of. A live
//! smoke test runs against the installed `pi` with `CONCIERGE_LIVE_PI=1`;
//! see `tests/live.rs`.
//!
//! [`QuestionRequest`]: ensemblr_harness::QuestionRequest

mod config;
mod options;
mod pi;
mod placement;
mod session;
mod translate;
mod wire;

pub use config::{session_directory, session_file};
pub use pi::{OLDEST_SUPPORTED, Pi, TESTED_VERSIONS};
pub use placement::{
    DiscoveredSession, find_session_file, session_file_name, sessions_by_cwd, sessions_for_cwd,
};
pub use session::{PiBackend, PiSession, session_not_found};

/// Concierge's Pi extension, which a session loads with `-e`: it makes Pi
/// ask before every tool call, adds the `AskUserQuestion` tool, and adds
/// the Task's own MCP servers. The daemon writes it under its own data
/// directory as [`EXTENSION_FILE`].
pub const EXTENSION: &str = include_str!("../extension/concierge.ts");

/// The name [`EXTENSION`] is written under. Pi loads a `.ts` file as
/// TypeScript.
pub const EXTENSION_FILE: &str = "concierge.ts";
