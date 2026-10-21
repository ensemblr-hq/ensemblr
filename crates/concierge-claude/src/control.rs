//! The control protocol: requests and answers that travel beside the
//! conversation on the same two pipes.
//!
//! Either side can send a `control_request` with a `request_id` it picks;
//! the other answers with a `control_response` that echoes the id. Claude
//! Code can also withdraw a request of its own with a
//! `control_cancel_request`. Shapes read from the TypeScript Agent SDK
//! 0.3.293 and `claude-agent-sdk-rs` 0.6.4, and checked against Claude Code
//! 2.1.292 in the recordings under `tests/fixtures/`.

use concierge_harness::{Event, PermissionRequest, PermissionRequestId, QuestionRequest};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::incoming::Incoming;

/// The name of Claude Code's tool that asks the user Questions.
const QUESTION_TOOL: &str = "AskUserQuestion";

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

/// Sorts a `control_request` from Claude Code. A permission request goes
/// to whoever drives the session. Anything else, including a permission
/// request this crate can't read, the session turns down itself: Claude
/// Code waits for an answer to every request, so leaving one unanswered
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
