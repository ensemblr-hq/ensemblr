//! The [`Event`]s a Claude Code session would send, built from what Pi
//! said instead.

use ensemblr_harness::{
    AssistantMessage, ContentBlock, Event, Init, Message, SystemMessage, UserContent, UserMessage,
};
use serde_json::{Map, Value, json};

pub(super) use ensemblr_harness::build::{
    Ending, not_signed_in, partial, replay, result, untaken_replay,
};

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
    [input, read, write]
        .iter()
        .any(|&count| count > 0)
        .then(|| {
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
