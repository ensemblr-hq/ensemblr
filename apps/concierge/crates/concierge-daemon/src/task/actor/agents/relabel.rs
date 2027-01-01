//! What an agent's Harness says, made the Task's: its messages and calls
//! belong to the call the agent runs under, and the ids it gives its calls
//! carry that call, since two Harnesses may pick the same ones.

use ensemblr_harness::{
    AssistantMessage, ContentBlock, Event, PATCH_CALL, PermissionRequest, QuestionRequest,
    UserMessage,
};
use serde_json::Value;

/// `event` as the Task takes it from the agent `agent`, which runs under
/// `call`.
pub(super) fn relabeled(event: Event, agent: &str, call: &str) -> Event {
    let own = |id: String| format!("{call}/{id}");
    match event {
        Event::Assistant(message) => Event::Assistant(AssistantMessage {
            message: ensemblr_harness::Message {
                content: blocks(message.message.content, own),
                ..message.message
            },
            parent_tool_use_id: Some(call.to_owned()),
            ..message
        }),
        Event::User(message) => Event::User(UserMessage {
            message: ensemblr_harness::UserContent {
                content: blocks(message.message.content, own),
                ..message.message
            },
            parent_tool_use_id: Some(call.to_owned()),
            ..message
        }),
        Event::PermissionRequest(request) => {
            Event::PermissionRequest(permission(request, agent, own))
        }
        Event::ToolGate(request) => Event::ToolGate(permission(request, agent, own)),
        Event::Question(request) => Event::Question(QuestionRequest {
            tool_use_id: request.tool_use_id.map(own),
            ..request
        }),
        other => other,
    }
}

/// `content` with every call it makes or answers named by `own`.
fn blocks(content: Vec<ContentBlock>, own: impl Fn(String) -> String) -> Vec<ContentBlock> {
    content
        .into_iter()
        .map(|block| match block {
            ContentBlock::ToolUse {
                id,
                name,
                input,
                extra,
            } => ContentBlock::ToolUse {
                id: own(id),
                name,
                input,
                extra,
            },
            ContentBlock::ToolResult {
                tool_use_id,
                content,
                is_error,
                extra,
            } => ContentBlock::ToolResult {
                tool_use_id: own(tool_use_id),
                content,
                is_error,
                extra,
            },
            other => other,
        })
        .collect()
}

/// `request` asked by `agent`, about a call named by `own`. An empty call id
/// stays empty: it names none.
fn permission(
    request: PermissionRequest,
    agent: &str,
    own: impl Fn(String) -> String,
) -> PermissionRequest {
    let extra = request
        .extra
        .into_iter()
        .map(|(key, value)| match value {
            Value::String(patch) if key == PATCH_CALL => (key, Value::String(own(patch))),
            value => (key, value),
        })
        .collect();
    PermissionRequest {
        tool_use_id: request
            .tool_use_id
            .map(|id| if id.is_empty() { id } else { own(id) }),
        agent_id: Some(agent.to_owned()),
        extra,
        ..request
    }
}
