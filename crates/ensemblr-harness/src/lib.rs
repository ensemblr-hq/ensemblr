//! What every Harness shares (ADR 0087, ADR 0089).
//!
//! A Task runs on a Harness: Claude Code, Codex, Pi, or whichever the
//! daemon learns next. Each has a crate of its own that drives the
//! Harness's program in its own protocol (`ensemblr-claude`,
//! `ensemblr-codex`, `ensemblr-pi`), and
//! each hands the daemon the same things, which live here so that no
//! Harness's crate depends on another's:
//!
//! - [`Event`], the one event model: what a session says, as typed values
//!   ([`Init`], [`AssistantMessage`], [`UserMessage`], [`PartialMessage`],
//!   [`TurnResult`], [`Background`] work such as Subagents, and the rest).
//!   [`context_window`], [`AssistantMessage::context_window_used`],
//!   [`TurnResult::context_window`] and [`SystemMessage::compaction`] say
//!   how full a session's context window is.
//! - [`Backend`] starts a [`Session`]. A session reads [`Event`]s, answers
//!   [`PermissionRequest`]s and [`QuestionRequest`]s, switches
//!   [`PermissionMode`]s and models, interrupts and stops, and says which
//!   models and slash commands it offers ([`SessionOptions`]) and which MCP
//!   servers it loaded ([`McpServerStatus`]). [`SessionError`] and
//!   [`StartError`] say what went wrong.
//! - [`SpawnSettings`] and [`SessionStart`] say what a process starts with,
//!   and a [`Wrapper`] such as an OS sandbox can start it; nothing in them
//!   can narrow the user's own setup.
//! - [`HarnessProcess`] is the process itself, in a group of its own, and
//!   [`Lines`] reads its stdout. A [`GroupLedger`] hears of every group
//!   started, so a daemon that dies can't leave one behind for good.
//! - [`locate_program`] finds a Harness's program the way the user's login
//!   shell would, [`probe`] asks it about itself ([`CliVersion`],
//!   [`LoginStatus`]), and [`CliError`] and [`LocateError`] say why that
//!   failed.
//! - What a translator hands on and keeps in step: [`Output`], the events
//!   and protocol lines it makes ([`deliver`] hands them on), [`Turns`],
//!   which holds the messages sent while a turn runs, and [`RequestIds`].
//!   The [`build`] module makes the events they all make the same way.

mod backend;
pub mod build;
mod context_window;
mod discovery;
mod error;
mod event;
mod ledger;
mod locate;
mod mcp;
mod options;
mod permission;
mod probe;
mod process;
mod question;
mod settings;
mod translate;
mod version;

pub use backend::{Backend, BranchPoint, Exit, PendingMcpStatus, PendingTitle, Session};
pub use context_window::{Compaction, context_window};
pub use discovery::{
    DiscoveryBudget, DiscoveryError, DiscoveryItem, DiscoveryLimits, DiscoveryOverflow,
    bounded_directories, directory_entries, discover_for_cwd, first_json_record, sort_newest_first,
};
pub use error::{CliError, LocateError, SessionError, StartError};
pub use event::{
    AssistantError, AssistantMessage, BRANCH_POINT, Background, BackgroundEnded, BackgroundOutcome,
    BackgroundStarted, CommandOutput, ContentBlock, Delta, Event, IMAGE_NOTE, Init, McpServer,
    Message, MessageDelta, PartialMessage, RateLimit, ResultSubtype, StreamEvent, SystemMessage,
    TOOL_GATE_HOLD, TOOL_GATE_TIMEOUT, TurnResult, UserContent, UserMessage, image_note,
    result_image, starts_subagent,
};
pub use ledger::{GroupLedger, Registration};
pub use locate::{
    Located, find_quickly, locate_program, login_path, user_login_environment,
    with_install_directories,
};
pub use mcp::{
    McpServerConfig, McpServerState, McpServerStatus, McpTool, mcp_servers, mcp_tool_prefix,
};
pub use options::{DEFAULT_EFFORT_KEY, ModelOption, SessionOptions, SlashCommand, default_model};
pub use permission::{PermissionDecision, PermissionRequest, PermissionRequestId};
pub use probe::{LoginStatus, ask, check_version, probe};
pub use process::{HarnessProcess, Lines};
pub use question::{
    Answers, DECLINED, Question, QuestionOption, QuestionRequest, Reply, ReplyError,
};
pub use settings::{
    PermissionMode, SKILLS_DIRECTORY, SessionStart, SettingSource, SpawnSettings, Wrapper,
    apply_environment,
};
pub use translate::{Outbox, Output, RequestIds, Turns, collect, deliver, try_collect};
pub use version::{CliVersion, ParseVersionError};
