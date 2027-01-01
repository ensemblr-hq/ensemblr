//! What a Harness's process says, as typed values: the one event model the
//! daemon reads, whichever Harness runs the Task (ADR 0087).
//!
//! The shapes are Claude Code's stream-json, which the other Harnesses'
//! crates translate their own protocols into. The recordings they were
//! checked against (Claude Code 2.1.292, and the TypeScript Agent SDK 0.3.293
//! built against 2.1.293) live in `ensemblr-claude`, which reads them.
//!
//! The protocols drift between releases, so nothing here fails on
//! something new. A message a Harness's crate doesn't know, or a known one in
//! a shape it doesn't expect, arrives as [`Event::Unknown`] with its JSON
//! intact. Fields a known message gains land in the `extra` map of the
//! message, block or delta that carries them, and so do the many fields the
//! daemon has no use for yet.

mod background;
mod content;
mod partial;

use std::time::Duration;

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::permission::{PermissionRequest, PermissionRequestId};
use crate::question::QuestionRequest;

pub use background::{
    Background, BackgroundEnded, BackgroundKind, BackgroundOutcome, BackgroundOutput,
    BackgroundStarted, BackgroundStatus, BackgroundTask, TaskUsage, background_kind,
    starts_subagent,
};
pub use content::{ContentBlock, IMAGE_NOTE, Message, UserContent, image_note, result_image};
pub use ensemblr_base::harness_activity::{Goal, GoalChange, GoalStatus};
use ensemblr_base::{CancelledBy, Limit, TurnFailure};
pub use partial::{Delta, MessageDelta, StreamEvent};

/// How long a Harness waits for the answer to an [`Event::ToolGate`]
/// before it gives up. Codex then lets the call through, so the gate must
/// answer every one well before; Claude Code blocks it (ADR 0169).
pub const TOOL_GATE_TIMEOUT: Duration = Duration::from_hours(24);

/// How long the daemon may hold an [`Event::ToolGate`] for the user: an
/// hour short of [`TOOL_GATE_TIMEOUT`], so a held call is refused, never
/// let through by the timeout.
pub const TOOL_GATE_HOLD: Duration = TOOL_GATE_TIMEOUT.saturating_sub(Duration::from_hours(1));

/// One message from a running `claude` process.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The session's tools, model and permission mode. Claude Code sends one
    /// at the start of every turn.
    Init(Init),
    /// Any other `system` message: status changes, hook progress,
    /// compaction boundaries and the like.
    System(SystemMessage),
    /// Work Claude Code runs beside the conversation started or ended: a
    /// Subagent, or a shell command left running in the background.
    Background(Background),
    /// The Harness confirmed its current goal, or confirmed it has none.
    Goal(Option<Goal>),
    /// A complete assistant message: text, thinking or a tool call.
    Assistant(AssistantMessage),
    /// A user message Claude Code adds to the conversation: a tool result,
    /// or the note that the user interrupted a turn.
    User(UserMessage),
    /// A piece of an assistant message still being written.
    Partial(PartialMessage),
    /// The end of a turn.
    Result(TurnResult),
    /// Why the turn is failing, as classified by the driver before its result.
    Failure(HarnessFailure),
    /// The Harness is retrying a request by itself.
    Retry(Retry),
    /// A compaction started, failed or was cancelled.
    Compaction(CompactionPhase),
    /// A warning that does not fail the turn.
    Warning(HarnessWarning),
    /// What a local slash command such as `/mcp` or `/context` printed.
    /// Claude Code runs those itself, without the model, and answers them
    /// with this and a [`TurnResult`] whose `local_command` names the
    /// command, never with a replay of the message.
    CommandOutput(CommandOutput),
    /// Claude wants to use a tool and needs the user's answer first. Answer
    /// it with [`Session::answer_permission`](crate::Session::answer_permission).
    PermissionRequest(PermissionRequest),
    /// A tool call about to run, before the Harness's own permission flow,
    /// from the `PreToolUse` hook [`SpawnSettings::gate_tool_calls`](crate::SpawnSettings::gate_tool_calls)
    /// registers. Answer it with
    /// [`Session::answer_permission`](crate::Session::answer_permission):
    /// an allow lets the call continue to the Harness's permission rules
    /// (which may still ask with [`Event::PermissionRequest`]), a deny refuses it with
    /// its message, and with `interrupt` ends the turn. A session that
    /// can't hand one on answers it deny itself. Only a session started
    /// with the setting sends it.
    ToolGate(PermissionRequest),
    /// Claude asks the user Questions and waits for the answers. Answer it
    /// with [`Session::answer_permission`](crate::Session::answer_permission)
    /// and what [`QuestionRequest::answer`] or [`QuestionRequest::decline`]
    /// makes.
    Question(QuestionRequest),
    /// Claude Code withdrew a permission request, or Questions, it no
    /// longer needs answered, for example because the turn was interrupted.
    PermissionCancelled(PermissionRequestId),
    /// Where the account stands against its usage limits. Drivers whose
    /// Harness reports none never send it.
    RateLimit(RateLimit),
    /// A message this crate doesn't understand, kept as it arrived. A
    /// control request the session turned down for Claude Code arrives
    /// here too, for the record.
    Unknown(Value),
}

/// Why a turn is failing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessFailure {
    /// The driver’s classification.
    pub kind: FailureKind,
    /// The original error text, if reported.
    pub text: Option<String>,
    /// The HTTP status, if reported.
    pub http_status: Option<u16>,
}

/// A failed turn’s driver classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    /// The Harness has no eligible sign-in.
    NotSignedIn,
    /// The account cannot make the request.
    AccountBlocked,
    /// The account cannot pay for the request.
    Billing,
    /// The provider’s rate limit was reached.
    RateLimit,
    /// The provider could not serve the request.
    ProviderUnavailable,
    /// The provider connection was lost.
    Disconnected,
    /// The provider rejected the request.
    InvalidRequest,
    /// The chosen model could not be used.
    ModelUnavailable,
    /// The request no longer fits the context window.
    ContextFull,
    /// The turn reached a run or output limit.
    Limit(LimitKind),
    /// The model refused.
    Refusal,
    /// The Harness or a hook stopped the turn.
    Cancelled {
        /// Whether a hook stopped the turn.
        by_hook: bool,
    },
    /// The failure has no more specific classification.
    Other,
}

/// The limit that ended a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitKind {
    /// Output tokens.
    Output,
    /// Turns.
    Turns,
    /// Spend.
    Spend,
    /// Attempts.
    Attempts,
}

impl From<FailureKind> for TurnFailure {
    /// The code both apps keep for what a driver classified. A driver says
    /// when a rate limit resets in an event of its own, so the code comes
    /// without the time.
    fn from(kind: FailureKind) -> Self {
        match kind {
            FailureKind::NotSignedIn => Self::NotSignedIn,
            FailureKind::AccountBlocked => Self::AccountBlocked,
            FailureKind::Billing => Self::Billing,
            FailureKind::RateLimit => Self::RateLimit { resets_at: None },
            FailureKind::ProviderUnavailable => Self::ProviderUnavailable,
            FailureKind::Disconnected => Self::Disconnected,
            FailureKind::InvalidRequest => Self::InvalidRequest,
            FailureKind::ModelUnavailable => Self::ModelUnavailable,
            FailureKind::ContextFull => Self::ContextFull,
            FailureKind::Refusal => Self::Refusal,
            FailureKind::Other => Self::Other,
            FailureKind::Limit(limit) => Self::LimitReached {
                limit: match limit {
                    LimitKind::Output => Limit::Output,
                    LimitKind::Turns => Limit::Turns,
                    LimitKind::Spend => Limit::Spend,
                    LimitKind::Attempts => Limit::Attempts,
                },
            },
            FailureKind::Cancelled { by_hook: true } => Self::Cancelled {
                by: CancelledBy::Hook,
            },
            FailureKind::Cancelled { by_hook: false } => Self::Cancelled {
                by: CancelledBy::Harness,
            },
        }
    }
}

/// A retry initiated by the Harness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retry {
    /// The current attempt, if reported.
    pub attempt: Option<u32>,
    /// The maximum attempts, if reported.
    pub max_attempts: Option<u32>,
    /// Milliseconds until the next attempt, if reported.
    pub delay_ms: Option<u64>,
    /// The original error text, if reported.
    pub text: Option<String>,
    /// The HTTP status, if reported.
    pub http_status: Option<u16>,
}

/// The start or unsuccessful end of a compaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactionPhase {
    /// Compaction started.
    Started,
    /// Compaction failed.
    Failed {
        /// The original error text, if reported.
        text: Option<String>,
    },
    /// Compaction was cancelled.
    Cancelled,
}

/// A warning that did not fail the turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessWarning {
    /// What produced the warning.
    pub source: HarnessWarningSource,
    /// The name reported by the source, if available.
    pub name: Option<String>,
    /// The original warning text.
    pub text: String,
}

/// What produced a warning in the Harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessWarningSource {
    /// A hook.
    Hook,
    /// An extension.
    Extension,
    /// Harness configuration.
    Config,
    /// The Harness itself.
    Harness,
}

/// The `system` message with subtype `init`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Init {
    /// The Claude Code session id.
    pub session_id: String,
    /// The working directory.
    #[serde(default)]
    pub cwd: String,
    /// The model the turn runs on.
    #[serde(default)]
    pub model: String,
    /// The permission mode, as the CLI names it.
    #[serde(default, rename = "permissionMode")]
    pub permission_mode: String,
    /// The version of the CLI.
    #[serde(default)]
    pub claude_code_version: String,
    /// Every tool Claude can call, MCP tools included.
    #[serde(default)]
    pub tools: Vec<String>,
    /// The MCP servers and whether each connected.
    #[serde(default)]
    pub mcp_servers: Vec<McpServer>,
    /// Slash commands and skills the user can run.
    #[serde(default)]
    pub slash_commands: Vec<String>,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// An MCP server listed in [`Init`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct McpServer {
    /// The server's name.
    pub name: String,
    /// Whether it connected, as the CLI words it (`connected`, `failed`,
    /// `pending` and so on).
    #[serde(default)]
    pub status: String,
    /// Everything else about it, such as where its definition came from.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A `system` message other than `init`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SystemMessage {
    /// What kind of system message it is: `status`, `hook_started`,
    /// `compact_boundary` and so on.
    pub subtype: String,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A complete assistant message.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AssistantMessage {
    /// The message itself, shaped like a Messages API message.
    pub message: Message,
    /// The tool call of the subagent that wrote this, if a subagent did.
    #[serde(default)]
    pub parent_tool_use_id: Option<String>,
    /// The Claude Code session id.
    #[serde(default)]
    pub session_id: String,
    /// Why the message stands in for one the API couldn't produce. Claude
    /// Code writes such messages itself, with the model `<synthetic>`.
    #[serde(default)]
    pub error: Option<AssistantError>,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Why an assistant message reports an error instead of an answer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum AssistantError {
    /// The user isn't logged in, or their login stopped working. They need
    /// to run `claude /login`.
    AuthenticationFailed,
    /// The account can't pay for the request.
    BillingError,
    /// The account hit a rate limit.
    RateLimit,
    /// The API is overloaded.
    Overloaded,
    /// The API rejected the request.
    InvalidRequest,
    /// The API failed.
    ServerError,
    /// The answer ran out of output tokens.
    MaxOutputTokens,
    /// The Harness lost its connection to the provider mid-answer (Codex's
    /// `responseStreamDisconnected` and `httpConnectionFailed`).
    Disconnected,
    /// Anything else, under the name the CLI gave it.
    Other(String),
}

impl From<String> for AssistantError {
    fn from(name: String) -> Self {
        match name.as_str() {
            "authentication_failed" => Self::AuthenticationFailed,
            "billing_error" => Self::BillingError,
            "rate_limit" => Self::RateLimit,
            "overloaded" => Self::Overloaded,
            "invalid_request" => Self::InvalidRequest,
            "server_error" => Self::ServerError,
            "max_output_tokens" => Self::MaxOutputTokens,
            _ => Self::Other(name),
        }
    }
}

/// A user message Claude Code adds to the conversation.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct UserMessage {
    /// The message itself.
    pub message: UserContent,
    /// The tool call of the subagent this belongs to, if any.
    #[serde(default)]
    pub parent_tool_use_id: Option<String>,
    /// The Claude Code session id.
    #[serde(default)]
    pub session_id: String,
    /// The structured output of the tool whose result this message carries.
    /// Its shape depends on the tool.
    #[serde(default)]
    pub tool_use_result: Option<Value>,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl UserMessage {
    /// Whether this carries the result of a call that only started work in
    /// the background, such as an `Agent` call whose Subagent goes on by
    /// itself, rather than what the work came to. Its
    /// [`BackgroundEnded`] says that later.
    #[must_use]
    pub fn launched_in_background(&self) -> bool {
        self.tool_use_result
            .as_ref()
            .and_then(|result| result.get("status"))
            .and_then(Value::as_str)
            == Some(ASYNC_LAUNCHED)
    }

    /// Whether this echoes a message Claude took from stdin, which
    /// `--replay-user-messages` asks for, rather than one Claude Code added
    /// itself, such as a tool result. Messages merged into one turn come
    /// back as one replay.
    #[must_use]
    pub fn is_replay(&self) -> bool {
        self.extra.get("isReplay") == Some(&Value::Bool(true))
    }

    /// Whether the Harness kept the message this replays in its session.
    /// False only for a replay a translator made up so the daemon stops
    /// waiting for a message the Harness refused or never put in its
    /// conversation, such as a prompt Pi had no API key for
    /// ([`build::untaken_replay`](crate::build::untaken_replay)): it ends
    /// the wait, but proves no session to resume.
    #[must_use]
    pub fn was_kept(&self) -> bool {
        self.extra.get(UNTAKEN) != Some(&Value::Bool(true))
    }

    /// Where a Session branch at this replayed message forks: the Harness's
    /// id for the last message it holds before this one, which the branch
    /// keeps up to and including ([`Backend::branch`](crate::Backend::branch)).
    /// Claude Code's driver sets it to the `uuid` of the last top-level
    /// message before the replay, Codex's to the previous turn's id. `None`
    /// on the first message, and on a Harness that can't branch.
    #[must_use]
    pub fn branch_point(&self) -> Option<&str> {
        self.extra.get(BRANCH_POINT).and_then(Value::as_str)
    }
}

/// The key that marks a replay of a message the Harness never kept.
pub(crate) const UNTAKEN: &str = "conciergeUntaken";

/// The key a driver puts a replay's [`UserMessage::branch_point`] under.
pub const BRANCH_POINT: &str = "branchPoint";

/// What a Harness reports about its account's usage limits (Claude Code's
/// `rate_limit_event`, Codex's `account/rateLimits/updated`). The daemon
/// shows the plan's usage, and the reset time of a limit a turn hit.
#[derive(Debug, Clone, PartialEq)]
pub struct RateLimit {
    /// The Harness's word for where the account stands: `allowed`,
    /// `allowed_warning`, `rejected`.
    pub status: String,
    /// When the window resets, in milliseconds since the Unix epoch.
    pub resets_at: Option<i64>,
    /// Which window: `five_hour`, `seven_day` and the like.
    pub window: Option<String>,
    /// How much of the window is used, from 0 to 1.
    pub utilization: Option<f64>,
    /// Everything else the report held.
    pub extra: Map<String, Value>,
}

/// A piece of an assistant message still being written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PartialMessage {
    /// The streaming event, as the Messages API sends it.
    pub event: StreamEvent,
    /// The tool call of the subagent writing this, if a subagent is.
    #[serde(default)]
    pub parent_tool_use_id: Option<String>,
    /// The Claude Code session id.
    #[serde(default)]
    pub session_id: String,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The end of a turn.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TurnResult {
    /// How the turn ended.
    pub subtype: ResultSubtype,
    /// Whether the turn ended in an error. An interrupted turn does.
    #[serde(default)]
    pub is_error: bool,
    /// The final text of the turn, when it has one.
    #[serde(default)]
    pub result: Option<String>,
    /// The Claude Code session id.
    #[serde(default)]
    pub session_id: String,
    /// The model round trips the turn took.
    #[serde(default)]
    pub num_turns: u32,
    /// How long the turn took.
    #[serde(default)]
    pub duration_ms: u64,
    /// The estimated cost so far, cumulative across the session's turns.
    #[serde(default)]
    pub total_cost_usd: f64,
    /// Why the model stopped, when it did.
    #[serde(default)]
    pub stop_reason: Option<String>,
    /// What went wrong, for a turn that ended in an error.
    #[serde(default, deserialize_with = "null_as_default")]
    pub errors: Vec<String>,
    /// The local slash command the turn ran, such as `mcp`, when Claude
    /// Code answered the message itself. Such a turn never replays the
    /// message it took.
    #[serde(default)]
    pub local_command: Option<String>,
    /// Everything else in the message.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What a local slash command printed.
///
/// Claude Code 2.1.296 sends it as an assistant message with the model
/// `<synthetic>` and a top-level `local_command_run`; its types also define
/// a `system` message with subtype `local_command_output`. Both arrive as
/// this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    /// The command, without the slash, when Claude Code named it.
    pub command: Option<String>,
    /// What it printed, usually Markdown.
    pub text: String,
}

/// The status of a tool result that says its work goes on in the
/// background.
const ASYNC_LAUNCHED: &str = "async_launched";

impl TurnResult {
    /// Where a Session branch at the next message forks when the process
    /// that ran this turn has ended by then: the Harness's id for the last
    /// message the turn left. Claude Code's driver sets it; `None` on the
    /// other Harnesses, whose replays always name their point.
    #[must_use]
    pub fn branch_point(&self) -> Option<&str> {
        self.extra.get(BRANCH_POINT).and_then(Value::as_str)
    }
}

/// How a turn ended.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum ResultSubtype {
    /// The turn finished. It can still report an error, such as a missing
    /// login; see [`TurnResult::is_error`].
    Success,
    /// The turn stopped partway, for example because it was interrupted.
    ErrorDuringExecution,
    /// The turn hit its limit on model round trips.
    ErrorMaxTurns,
    /// The turn hit its spending limit.
    ErrorMaxBudgetUsd,
    /// Anything else, under the name the CLI gave it.
    Other(String),
}

impl ResultSubtype {
    /// Whether the turn ended in an error, whatever `is_error` says. A
    /// subtype this crate doesn't know isn't taken as one: a new way to end
    /// a turn may well be a normal one.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        matches!(
            self,
            Self::ErrorDuringExecution | Self::ErrorMaxTurns | Self::ErrorMaxBudgetUsd
        )
    }
}

impl From<String> for ResultSubtype {
    fn from(name: String) -> Self {
        match name.as_str() {
            "success" => Self::Success,
            "error_during_execution" => Self::ErrorDuringExecution,
            "error_max_turns" => Self::ErrorMaxTurns,
            "error_max_budget_usd" => Self::ErrorMaxBudgetUsd,
            _ => Self::Other(name),
        }
    }
}

/// Reads JSON `null` as the type's default, for fields the CLI sends as
/// either a value or `null`.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
mod tests;
