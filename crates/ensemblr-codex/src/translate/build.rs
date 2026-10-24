//! The [`Event`]s a Claude Code session would send, built from what Codex
//! said instead.

use ensemblr_harness::{
    AssistantError, AssistantMessage, ContentBlock, Event, Init, McpServer, Message, UserContent,
    UserMessage,
};
use serde_json::{Map, Value, json};

pub(super) use ensemblr_harness::build::{
    Ending, not_signed_in, partial, replay, result, untaken_replay,
};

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

/// The answer of a turn that failed for `error`, as Claude Code's API
/// errors arrive: it says nothing, so nothing new shows in a history, and
/// its error names the kind.
pub(super) fn failed_answer(session: &str, model: &str, error: AssistantError) -> Event {
    let mut answer = assistant(session, "", model, None, Vec::new(), None);
    answer.error = Some(error);
    Event::Assistant(answer)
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
