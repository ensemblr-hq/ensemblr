//! What a `claude` process writes on stdout, as typed values.
//!
//! Shapes checked against Claude Code 2.1.292 (the recordings in
//! `tests/fixtures/`) and the TypeScript Agent SDK 0.3.293, which was built
//! against 2.1.293.
//!
//! The protocol drifts between CLI releases, so nothing here fails on
//! something new. A message type this crate doesn't know, or a known one in
//! a shape it doesn't expect, arrives as [`Event::Unknown`] with its JSON
//! intact. Fields a known message gains land in the `extra` map of the
//! message, block or delta that carries them, and so do the many fields the
//! daemon has no use for yet.

mod background;
mod content;
mod partial;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::control::{self, ControlRequest, ControlResponse};
use crate::permission::{PermissionRequest, PermissionRequestId};
use crate::question::QuestionRequest;

pub use background::{
    Background, BackgroundEnded, BackgroundOutcome, BackgroundStarted, starts_subagent,
};
pub use content::{ContentBlock, Message, UserContent};
pub use partial::{Delta, MessageDelta, StreamEvent};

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
    /// A complete assistant message: text, thinking or a tool call.
    Assistant(AssistantMessage),
    /// A user message Claude Code adds to the conversation: a tool result,
    /// or the note that the user interrupted a turn.
    User(UserMessage),
    /// A piece of an assistant message still being written.
    Partial(PartialMessage),
    /// The end of a turn.
    Result(TurnResult),
    /// What a local slash command such as `/mcp` or `/context` printed.
    /// Claude Code runs those itself, without the model, and answers them
    /// with this and a [`TurnResult`] whose `local_command` names the
    /// command, never with a replay of the message.
    CommandOutput(CommandOutput),
    /// Claude wants to use a tool and needs the user's answer first. Answer
    /// it with [`Session::answer_permission`](crate::Session::answer_permission).
    PermissionRequest(PermissionRequest),
    /// Claude asks the user Questions and waits for the answers. Answer it
    /// with [`Session::answer_permission`](crate::Session::answer_permission)
    /// and what [`QuestionRequest::answer`] or [`QuestionRequest::decline`]
    /// makes.
    Question(QuestionRequest),
    /// Claude Code withdrew a permission request, or Questions, it no
    /// longer needs answered, for example because the turn was interrupted.
    PermissionCancelled(PermissionRequestId),
    /// A message this crate doesn't understand, kept as it arrived. A
    /// control request the session turned down for Claude Code arrives
    /// here too, for the record.
    Unknown(Value),
}

impl Event {
    /// Whether this event says the user isn't logged in to Claude Code. The
    /// UIs turn it into "run `claude /login`".
    #[must_use]
    pub fn is_not_logged_in(&self) -> bool {
        matches!(
            self,
            Self::Assistant(AssistantMessage {
                error: Some(AssistantError::AuthenticationFailed),
                ..
            })
        )
    }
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

/// Where an assistant message names the local slash command it answers.
const LOCAL_COMMAND_RUN: &str = "local_command_run";

/// The status of a tool result that says its work goes on in the
/// background.
const ASYNC_LAUNCHED: &str = "async_launched";

impl CommandOutput {
    /// The output carried by `message`, an assistant message Claude Code
    /// wrote for a local slash command.
    fn from_assistant(message: AssistantMessage) -> Self {
        let command = message
            .extra
            .get(LOCAL_COMMAND_RUN)
            .and_then(|run| run.get("command"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let text = message
            .message
            .content
            .into_iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        Self { command, text }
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

/// A line from stdout, sorted by who handles it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Incoming {
    /// For whoever drives the session. Boxed: an event is many times the
    /// size of the other variants.
    Event(Box<Event>),
    /// The answer to a control request the session sent.
    ControlResponse(ControlResponse),
    /// A control request the session doesn't support and answers with an
    /// error.
    ControlRequest(ControlRequest),
}

impl Incoming {
    /// `event`, for whoever drives the session.
    pub(crate) fn event(event: Event) -> Self {
        Self::Event(Box::new(event))
    }
}

/// A line of stdout that isn't a JSON object.
#[derive(Debug, thiserror::Error)]
#[error("claude wrote a line that isn't a JSON object")]
pub(crate) struct NotJson(#[source] Option<serde_json::Error>);

/// Sorts one line of `claude` stdout.
pub(crate) fn parse_line(line: &str) -> Result<Incoming, NotJson> {
    let value: Value = serde_json::from_str(line).map_err(|error| NotJson(Some(error)))?;
    let Value::Object(mut object) = value else {
        return Err(NotJson(None));
    };
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Ok(match kind.as_str() {
        "system" if object.get("subtype").and_then(Value::as_str) == Some("init") => {
            // `subtype` names the variant here; it isn't a field of Init.
            let subtype = object.remove("subtype");
            typed_event::<Init>(object, Event::Init, subtype)
        }
        "system"
            if object.get("subtype").and_then(Value::as_str) == Some("local_command_output") =>
        {
            local_command_output(object)
        }
        "system" if object.get("subtype").and_then(Value::as_str) == Some("task_started") => {
            background(object, Background::Started)
        }
        "system" if object.get("subtype").and_then(Value::as_str) == Some("task_notification") => {
            background(object, Background::Ended)
        }
        "system" => typed_event(object, Event::System, None),
        "assistant" if object.get(LOCAL_COMMAND_RUN).is_some_and(Value::is_object) => {
            typed_event(object, command_output_event, None)
        }
        "assistant" => typed_event(object, Event::Assistant, None),
        "user" => typed_event(object, Event::User, None),
        "stream_event" => typed_event(object, Event::Partial, None),
        "result" => typed_event(object, Event::Result, None),
        "control_request" => control::parse_request(Value::Object(object)),
        "control_response" => control::parse_response(Value::Object(object)),
        "control_cancel_request" => control::parse_cancel(Value::Object(object)),
        _ => Incoming::event(Event::Unknown(Value::Object(object))),
    })
}

/// A `task_started` or `task_notification` system message as
/// [`Event::Background`], or as any other system message when it lacks
/// what one needs, such as the tool call that started the work.
fn background<T: DeserializeOwned>(
    object: Map<String, Value>,
    wrap: fn(T) -> Background,
) -> Incoming {
    let mut fields = object.clone();
    // They name the message; neither is a field of the payload.
    fields.remove("type");
    fields.remove("subtype");
    match T::deserialize(&Value::Object(fields)) {
        Ok(typed) => Incoming::event(Event::Background(wrap(typed))),
        Err(_) => typed_event(object, Event::System, None),
    }
}

fn command_output_event(message: AssistantMessage) -> Event {
    Event::CommandOutput(CommandOutput::from_assistant(message))
}

/// A `local_command_output` system message as [`Event::CommandOutput`], or
/// as any other system message if it carries no text.
fn local_command_output(object: Map<String, Value>) -> Incoming {
    if let Some(text) = object.get("content").and_then(Value::as_str) {
        return Incoming::event(Event::CommandOutput(CommandOutput {
            command: None,
            text: text.to_owned(),
        }));
    }
    tracing::warn!("claude sent a local command's output without its text");
    typed_event(object, Event::System, None)
}

/// Reads `object` as `T`, or keeps it raw if it doesn't fit. `restore` is a
/// field the caller took out before reading, put back for the raw copy.
fn typed_event<T: DeserializeOwned>(
    mut object: Map<String, Value>,
    wrap: fn(T) -> Event,
    restore: Option<Value>,
) -> Incoming {
    // `type` names the variant; it isn't a field of the payload.
    let kind = object.remove("type");
    let value = Value::Object(object);
    Incoming::event(match T::deserialize(&value) {
        Ok(typed) => wrap(typed),
        Err(error) => {
            tracing::warn!(%error, "claude sent a message in an unexpected shape; keeping it raw");
            let mut raw = value;
            if let Some(map) = raw.as_object_mut() {
                map.extend(kind.map(|kind| ("type".to_owned(), kind)));
                map.extend(restore.map(|subtype| ("subtype".to_owned(), subtype)));
            }
            Event::Unknown(raw)
        }
    })
}

/// Reads `value` as the known shape `K`, or hands it to `raw` unchanged.
/// The building block for enums that keep unknown variants as JSON.
pub(crate) fn known_or_raw<K: DeserializeOwned, T>(
    value: Value,
    known: impl FnOnce(K) -> T,
    raw: impl FnOnce(Value) -> T,
) -> T {
    match K::deserialize(&value) {
        Ok(typed) => known(typed),
        Err(_) => raw(value),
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
