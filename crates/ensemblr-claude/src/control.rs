//! The control protocol: requests and answers that travel beside the
//! conversation on the same two pipes.
//!
//! Either side can send a `control_request` with a `request_id` it picks;
//! the other answers with a `control_response` that echoes the id. Claude
//! Code can also withdraw a request of its own with a
//! `control_cancel_request`. Shapes read from the TypeScript Agent SDK
//! 0.3.293 and `claude-agent-sdk-rs` 0.6.4, and checked against Claude Code
//! 2.1.292 in the recordings under `tests/fixtures/`.

use ensemblr_harness::{
    Event, PermissionRequest, PermissionRequestId, QUESTION_TOOL, QuestionRequest,
};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::incoming::Incoming;

/// The id the session registers its `PreToolUse` hook under, when
/// `SpawnSettings::gate_tool_calls` asks for one, and its
/// `PreSkillShellCommand` hook when the shell is gated too; Claude Code
/// names it in each `hook_callback` (Ensemblr's gate, ADR 0104's
/// mechanism).
pub(crate) const GATE_CALLBACK: &str = "ensemblr-gate";

/// The hook event Claude Code asks about a command that runs while a skill
/// loads.
pub(crate) const SKILL_HOOK: &str = "PreSkillShellCommand";

/// The skill or command `request`, a gate's question, is loading, when it
/// asks about a command that runs while that loads and not about a tool call
/// (ADR 0309). Returns its name as Claude Code gives it, empty when it gives
/// none, and `None` for a tool call.
#[must_use]
pub fn skill_command(request: &PermissionRequest) -> Option<&str> {
    let text = |name: &str| request.extra.get(name).and_then(Value::as_str);
    (text("hook_event_name") == Some(SKILL_HOOK)).then(|| text("command_name").unwrap_or_default())
}

/// The answer to a control request the session sent.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ControlResponse {
    /// The id of the request it answers.
    pub(crate) request_id: String,
    /// The payload on success, the CLI's message on error.
    pub(crate) outcome: Result<Value, String>,
}

/// A control request from Claude Code that the session can't handle: a
/// subtype it doesn't support, or a permission request it can't read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ControlRequest {
    /// What to answer it under.
    pub(crate) request_id: String,
    /// What it asks for.
    pub(crate) subtype: String,
    /// The whole message, as it arrived.
    pub(crate) raw: Value,
}

#[derive(Deserialize)]
struct RawRequest {
    request_id: String,
    request: Map<String, Value>,
}

#[derive(Deserialize)]
struct RawResponse {
    response: ResponseBody,
}

#[derive(Deserialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
enum ResponseBody {
    Success {
        request_id: String,
        #[serde(default)]
        response: Value,
    },
    Error {
        request_id: String,
        #[serde(default)]
        error: String,
    },
}

#[derive(Deserialize)]
struct RawCancel {
    request_id: String,
}

/// Sorts the `control_request` in `value` from Claude Code, returning what
/// the session does with it. A permission request goes to whoever drives the
/// session, and so does a `hook_callback` of either gate hook, `PreToolUse`
/// or `PreSkillShellCommand`, as [`Event::ToolGate`]. Anything else, including
/// a permission request this crate can't read, the session turns down itself:
/// Claude Code waits for an answer to every request, so leaving one unanswered
/// would stall the turn.
pub(crate) fn parse_request(value: Value) -> Incoming {
    let Ok(RawRequest {
        request_id,
        mut request,
    }) = RawRequest::deserialize(&value)
    else {
        return unexpected(value);
    };
    let subtype = request
        .remove("subtype")
        .and_then(|subtype| subtype.as_str().map(str::to_owned))
        .unwrap_or_default();
    if subtype == "hook_callback"
        && let Some(gate) = tool_gate(&request_id, &request)
    {
        return Incoming::event(gate);
    }
    if subtype == "can_use_tool" {
        match CanUseTool::deserialize(Value::Object(request)) {
            Ok(fields) => {
                let id = PermissionRequestId::new(request_id);
                return Incoming::event(fields.into_event(id));
            }
            Err(error) => {
                tracing::warn!(%error, "claude sent a permission request in an unexpected shape");
            }
        }
    }
    Incoming::ControlRequest(ControlRequest {
        request_id,
        subtype,
        raw: value,
    })
}

/// Reads the answer to one of the session's own control requests.
pub(crate) fn parse_response(value: Value) -> Incoming {
    match RawResponse::deserialize(&value) {
        Ok(RawResponse { response }) => Incoming::ControlResponse(match response {
            ResponseBody::Success {
                request_id,
                response,
            } => ControlResponse {
                request_id,
                outcome: Ok(response),
            },
            ResponseBody::Error { request_id, error } => ControlResponse {
                request_id,
                outcome: Err(error),
            },
        }),
        Err(_) => unexpected(value),
    }
}

/// Reads Claude Code withdrawing a request of its own.
pub(crate) fn parse_cancel(value: Value) -> Incoming {
    match RawCancel::deserialize(&value) {
        Ok(RawCancel { request_id }) => Incoming::event(Event::PermissionCancelled(
            PermissionRequestId::new(request_id),
        )),
        Err(_) => unexpected(value),
    }
}

/// The `hook_callback` in `request`, sent as `request_id`, of either gate
/// hook, `PreToolUse` or `PreSkillShellCommand`, as the call it asks about:
/// Claude Code 2.1.310 sends `{callback_id, input, tool_use_id}`, the input
/// holding `tool_name`, `tool_input` and, inside a Subagent, `agent_id`.
/// Returns `None` for another callback or one this crate can't read, which
/// the session refuses (`pipes::turn_down`): a hook that errors lets the call
/// through.
fn tool_gate(request_id: &str, request: &Map<String, Value>) -> Option<Event> {
    if request.get("callback_id").and_then(Value::as_str) != Some(GATE_CALLBACK) {
        return None;
    }
    let mut input = request.get("input")?.as_object()?.clone();
    let Some(Value::String(tool_name)) = input.remove("tool_name") else {
        tracing::warn!("claude sent the gate a call without its tool");
        return None;
    };
    let text = |value: Option<Value>| match value {
        Some(Value::String(text)) => Some(text),
        _ => None,
    };
    let call = text(request.get("tool_use_id").cloned());
    let tool_use_id = text(input.remove("tool_use_id")).or(call);
    Some(Event::ToolGate(PermissionRequest {
        id: PermissionRequestId::new(request_id.to_owned()),
        tool_name,
        input: input.remove("tool_input").unwrap_or_default(),
        tool_use_id,
        display_name: None,
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id: text(input.remove("agent_id")),
        extra: input,
    }))
}

fn unexpected(value: Value) -> Incoming {
    tracing::warn!("claude sent a control message in an unexpected shape; keeping it raw");
    Incoming::event(Event::Unknown(value))
}

/// The fields of a `can_use_tool` request as they're written; its id lives
/// one level up, on the control request.
///
/// Only `tool_name` has to be there. The optional strings are read
/// leniently: one that turns into something else in a later CLI becomes
/// `None` instead of making the whole request unreadable.
#[derive(Deserialize)]
pub(crate) struct CanUseTool {
    tool_name: String,
    #[serde(default)]
    input: Value,
    #[serde(default, deserialize_with = "string_or_none")]
    tool_use_id: Option<String>,
    #[serde(default, deserialize_with = "string_or_none")]
    display_name: Option<String>,
    #[serde(default, deserialize_with = "string_or_none")]
    description: Option<String>,
    #[serde(default, deserialize_with = "string_or_none")]
    decision_reason: Option<String>,
    #[serde(default, deserialize_with = "string_or_none")]
    blocked_path: Option<String>,
    #[serde(default, deserialize_with = "string_or_none")]
    agent_id: Option<String>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

fn string_or_none<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(text) => Some(text),
        _ => None,
    })
}

impl CanUseTool {
    /// The event the request is: Questions when Claude calls
    /// `AskUserQuestion` with Questions this crate can read, a permission
    /// request otherwise.
    pub(crate) fn into_event(self, id: PermissionRequestId) -> Event {
        if self.tool_name == QUESTION_TOOL
            && let Some(request) =
                QuestionRequest::read(id.clone(), &self.input, self.tool_use_id.clone())
        {
            return Event::Question(request);
        }
        Event::PermissionRequest(self.into_request(id))
    }

    fn into_request(self, id: PermissionRequestId) -> PermissionRequest {
        PermissionRequest {
            id,
            tool_name: self.tool_name,
            input: self.input,
            tool_use_id: self.tool_use_id,
            display_name: self.display_name,
            description: self.description,
            decision_reason: self.decision_reason,
            blocked_path: self.blocked_path,
            agent_id: self.agent_id,
            extra: self.extra,
        }
    }
}

#[cfg(test)]
mod tests;
