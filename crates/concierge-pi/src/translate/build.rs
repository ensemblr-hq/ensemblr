//! The [`Event`]s a Claude Code session would send, built from what Pi
//! said instead.

use concierge_harness::{
    AssistantError, AssistantMessage, ContentBlock, Event, Init, Message, PartialMessage,
    ResultSubtype, StreamEvent, SystemMessage, TurnResult, UserContent, UserMessage,
};
use serde_json::{Map, Value, json};

/// An assistant message of `content` by `model`. `usage` is Claude Code's
/// shape of the request's token counts, where the daemon's context meter
/// reads how much of the window the conversation took.
pub(super) fn assistant(
    session: &str,
    id: &str,
    model: &str,
    content: Vec<ContentBlock>,
    usage: Option<Value>,
) -> AssistantMessage {
    let mut extra = Map::new();
    if let Some(usage) = usage {
        extra.insert("usage".to_owned(), usage);
    }
    AssistantMessage {
        message: Message {
            id: id.to_owned(),
            model: model.to_owned(),
            content,
            stop_reason: None,
            extra,
        },
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        error: None,
        extra: Map::new(),
    }
}

/// Pi's `usage` as Claude Code's: input, cache read and cache write tokens
/// add up to everything the model read. `None` when Pi counted nothing, as
/// for a request that failed.
pub(super) fn usage(usage: &Value) -> Option<Value> {
    let count = |field: &str| usage.get(field).and_then(Value::as_u64).unwrap_or(0);
    let (input, read, write) = (count("input"), count("cacheRead"), count("cacheWrite"));
    (input + read + write > 0).then(|| {
        json!({
            "input_tokens": input,
            "cache_read_input_tokens": read,
            "cache_creation_input_tokens": write,
            "output_tokens": count("output"),
        })
    })
}

/// A tool call: an assistant message with one `tool_use` block.
pub(super) fn tool_use(session: &str, model: &str, call: &str, tool: &str, input: Value) -> Event {
    let block = ContentBlock::ToolUse {
        id: call.to_owned(),
        name: tool.to_owned(),
        input,
        extra: Map::new(),
    };
    Event::Assistant(assistant(session, call, model, vec![block], None))
}

/// A user message carrying the result of the call `call`.
pub(super) fn tool_result(session: &str, call: &str, content: Value, is_error: bool) -> Event {
    Event::User(UserMessage {
        message: UserContent {
            content: vec![ContentBlock::ToolResult {
                tool_use_id: call.to_owned(),
                content,
                is_error,
                extra: Map::new(),
            }],
            extra: Map::new(),
        },
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        tool_use_result: None,
        extra: Map::new(),
    })
}

/// The replay that says Pi took `text`, as `--replay-user-messages` makes
/// Claude Code say it.
pub(super) fn replay(session: &str, text: &str) -> Event {
    let mut extra = Map::new();
    extra.insert("isReplay".to_owned(), Value::Bool(true));
    Event::User(UserMessage {
        message: UserContent {
            content: vec![ContentBlock::text(text)],
            extra: Map::new(),
        },
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        tool_use_result: None,
        extra,
    })
}

/// The start of a turn on `model`, offering `commands`. Pi has no way to
/// say which MCP servers it started.
pub(super) fn init(session: &str, cwd: &str, model: &str, commands: &[String]) -> Event {
    Event::Init(Init {
        session_id: session.to_owned(),
        cwd: cwd.to_owned(),
        model: model.to_owned(),
        permission_mode: String::new(),
        claude_code_version: String::new(),
        tools: Vec::new(),
        mcp_servers: Vec::new(),
        slash_commands: commands.to_vec(),
        extra: Map::new(),
    })
}

/// A piece of the answer still being written.
pub(super) fn partial(session: &str, event: StreamEvent) -> Event {
    Event::Partial(PartialMessage {
        event,
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        extra: Map::new(),
    })
}

/// The message that says a provider rejected Pi's credentials, the way
/// Claude Code says it isn't signed in.
pub(super) fn not_signed_in(session: &str, model: &str, text: &str) -> Event {
    let mut message = assistant(session, "", model, vec![ContentBlock::text(text)], None);
    message.error = Some(AssistantError::AuthenticationFailed);
    Event::Assistant(message)
}

/// The end of a compaction, with what it left as Claude Code reports it.
pub(super) fn compact_boundary(before: Option<u64>, after: Option<u64>) -> Event {
    let mut metadata = Map::new();
    if let Some(before) = before {
        metadata.insert("pre_tokens".to_owned(), before.into());
    }
    if let Some(after) = after {
        metadata.insert("post_tokens".to_owned(), after.into());
    }
    let mut extra = Map::new();
    extra.insert("compact_metadata".to_owned(), Value::Object(metadata));
    Event::System(SystemMessage {
        subtype: "compact_boundary".to_owned(),
        extra,
    })
}

/// How a turn ended.
pub(super) struct Ending<'a> {
    /// Whether it finished, as opposed to failing or being interrupted.
    pub(super) completed: bool,
    /// What went wrong, for a turn that failed.
    pub(super) error: Option<String>,
    /// Its final answer.
    pub(super) text: Option<String>,
    /// How long it took.
    pub(super) duration_ms: u64,
    /// The model it ran on.
    pub(super) model: &'a str,
    /// That model's context window, when Pi said it.
    pub(super) window: Option<u64>,
}

/// The end of a turn.
pub(super) fn result(session: &str, ending: Ending<'_>) -> Event {
    let mut extra = Map::new();
    if let Some(window) = ending.window {
        extra.insert(
            "modelUsage".to_owned(),
            json!({ending.model: {"contextWindow": window}}),
        );
    }
    Event::Result(TurnResult {
        subtype: if ending.completed {
            ResultSubtype::Success
        } else {
            ResultSubtype::ErrorDuringExecution
        },
        is_error: !ending.completed,
        result: ending.text,
        session_id: session.to_owned(),
        num_turns: 1,
        duration_ms: ending.duration_ms,
        total_cost_usd: 0.0,
        stop_reason: None,
        errors: ending.error.into_iter().collect(),
        local_command: None,
        extra,
    })
}
