//! The [`Event`]s a Claude Code session would send, built from what Codex
//! said instead.

use concierge_harness::{
    AssistantError, AssistantMessage, ContentBlock, Event, Init, McpServer, Message,
    PartialMessage, ResultSubtype, StreamEvent, TurnResult, UserContent, UserMessage,
};
use serde_json::{Map, Value, json};

/// An assistant message of `content` by `model`, under `parent` when a
/// Subagent wrote it. `used` is how many tokens the conversation took,
/// where the daemon's context meter reads it.
pub(super) fn assistant(
    session: &str,
    id: &str,
    model: &str,
    parent: Option<&str>,
    content: Vec<ContentBlock>,
    used: Option<u64>,
) -> AssistantMessage {
    let mut extra = Map::new();
    if let Some(used) = used {
        extra.insert("usage".to_owned(), json!({"input_tokens": used}));
    }
    AssistantMessage {
        message: Message {
            id: id.to_owned(),
            model: model.to_owned(),
            content,
            stop_reason: None,
            extra,
        },
        parent_tool_use_id: parent.map(str::to_owned),
        session_id: session.to_owned(),
        error: None,
        extra: Map::new(),
    }
}

/// A tool call: an assistant message with one `tool_use` block.
pub(super) fn tool_use(
    session: &str,
    model: &str,
    parent: Option<&str>,
    calls: Vec<(String, String, Value)>,
) -> Event {
    let id = calls.first().map(|(id, ..)| id.clone()).unwrap_or_default();
    let content = calls
        .into_iter()
        .map(|(id, name, input)| ContentBlock::ToolUse {
            id,
            name,
            input,
            extra: Map::new(),
        })
        .collect();
    Event::Assistant(assistant(session, &id, model, parent, content, None))
}

/// The result of the call `call`.
pub(super) fn tool_result(call: &str, content: Value, is_error: bool) -> ContentBlock {
    ContentBlock::ToolResult {
        tool_use_id: call.to_owned(),
        content,
        is_error,
        extra: Map::new(),
    }
}

/// A user message carrying tool results, under `parent` when they answer
/// a Subagent's calls.
pub(super) fn tool_results(
    session: &str,
    parent: Option<&str>,
    results: Vec<ContentBlock>,
) -> Event {
    Event::User(UserMessage {
        message: UserContent {
            content: results,
            extra: Map::new(),
        },
        parent_tool_use_id: parent.map(str::to_owned),
        session_id: session.to_owned(),
        tool_use_result: None,
        extra: Map::new(),
    })
}

/// The replay that says Codex took `text`, as `--replay-user-messages`
/// makes Claude Code say it.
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

/// The start of a turn, with the MCP servers Codex reported starting.
pub(super) fn init(session: &str, model: &str, servers: &[(String, String)]) -> Event {
    Event::Init(Init {
        session_id: session.to_owned(),
        cwd: String::new(),
        model: model.to_owned(),
        permission_mode: String::new(),
        claude_code_version: String::new(),
        tools: Vec::new(),
        mcp_servers: servers
            .iter()
            .map(|(name, status)| McpServer {
                name: name.clone(),
                status: status.clone(),
                extra: Map::new(),
            })
            .collect(),
        slash_commands: Vec::new(),
        extra: Map::new(),
    })
}

/// A piece of the answer `id` still being written.
pub(super) fn partial(session: &str, event: StreamEvent) -> Event {
    Event::Partial(PartialMessage {
        event,
        parent_tool_use_id: None,
        session_id: session.to_owned(),
        extra: Map::new(),
    })
}

/// The message that says the user isn't signed in, the way Claude Code
/// says it: the daemon offers to sign in on it.
pub(super) fn not_signed_in(session: &str, model: &str, text: &str) -> Event {
    let mut message = assistant(
        session,
        "",
        model,
        None,
        vec![ContentBlock::text(text)],
        None,
    );
    message.error = Some(AssistantError::AuthenticationFailed);
    Event::Assistant(message)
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
    /// The model it ran on, and that model's context window.
    pub(super) model: &'a str,
    /// The window, once Codex said it.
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
