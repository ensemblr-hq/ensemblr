//! Drives the user's own `claude` CLI over stream-json (ADR 0001).
//!
//! One long-lived `claude -p --input-format stream-json --output-format
//! stream-json` child per Task. The control protocol is reverse-read from the
//! TypeScript SDK and drifts between CLI releases, so it stays behind a small
//! backend trait and nothing outside this crate parses its messages.
//!
//! - [`Cli`] finds the user's `claude` the way their login shell would,
//!   reads its version and whether they're logged in ([`AuthStatus`]), and
//!   starts `claude auth login` for them ([`SignIn`]).
//! - [`Backend`] starts a [`Session`]; [`CliBackend`] is the one
//!   implementation, over the CLI. A session reads [`Event`]s, answers
//!   [`PermissionRequest`]s and Claude's [`QuestionRequest`]s, switches
//!   [`PermissionMode`]s and models, interrupts and stops, and says which
//!   models and slash commands it offers ([`SessionOptions`]), and which
//!   MCP servers it loaded ([`McpServerStatus`]).
//! - [`SpawnSettings`] and [`SessionStart`] say what a process starts with,
//!   and a [`Wrapper`] such as an OS sandbox can start it;
//!   nothing in them can narrow the user's own Claude Code setup.
//! - A [`GroupLedger`] hears of every `claude` process group a
//!   [`CliBackend`] starts, so a daemon that dies can't leave one behind
//!   for good.
//! - [`WarmSpare`] keeps one process started ahead of time for the next
//!   Chat.
//! - [`context_window`], [`AssistantMessage::context_window_used`],
//!   [`TurnResult::context_window`] and [`SystemMessage::compaction`] say how
//!   full a session's context window is.
//!
//! Message shapes were checked against Claude Code 2.1.292 in live
//! recordings (`tests/fixtures/`), the TypeScript Agent SDK 0.3.293 (built
//! against 2.1.293) and `claude-agent-sdk-rs` 0.6.4. [`TESTED_VERSIONS`]
//! is the range the daemon warns outside of. A live smoke test runs against
//! the installed CLI with `CONCIERGE_LIVE_CLAUDE=1`; see `tests/live.rs`.

mod auth;
mod backend;
mod cli;
mod command;
mod context_window;
mod control;
mod error;
mod event;
mod ledger;
mod locate;
mod mcp;
mod options;
mod outgoing;
mod permission;
mod process;
mod question;
mod session;
mod settings;
mod sign_in;
mod spare;
mod version;

pub use auth::{Account, AuthMethod, AuthStatus};
pub use backend::{Backend, Exit, PendingMcpStatus, PendingTitle, Session};
pub use cli::{Build, Cli, LoginStatus, probe};
pub use context_window::{Compaction, context_window};
pub use error::{CliError, LocateError, SessionError, StartError};
pub use event::{
    AssistantError, AssistantMessage, Background, BackgroundEnded, BackgroundOutcome,
    BackgroundStarted, CommandOutput, ContentBlock, Delta, Event, Init, McpServer, Message,
    MessageDelta, PartialMessage, ResultSubtype, StreamEvent, SystemMessage, TurnResult,
    UserContent, UserMessage, starts_subagent,
};
pub use ledger::{GroupLedger, Registration};
pub use locate::{Located, locate_program};
pub use mcp::{McpServerConfig, McpServerState, McpServerStatus, McpTool, mcp_tool_prefix};
pub use options::{ModelOption, SessionOptions, SlashCommand};
pub use permission::{PermissionDecision, PermissionRequest, PermissionRequestId};
pub use process::{HarnessProcess, Lines};
pub use question::{
    Answers, DECLINED, Question, QuestionOption, QuestionRequest, Reply, ReplyError,
};
pub use session::{CliBackend, CliSession};
pub use settings::{PermissionMode, SessionStart, SpawnSettings, Wrapper};
pub use sign_in::{SignIn, SignInEnd, SignInMethod};
pub use spare::WarmSpare;
pub use version::{CliVersion, OLDEST_SUPPORTED, ParseVersionError, TESTED_VERSIONS};
