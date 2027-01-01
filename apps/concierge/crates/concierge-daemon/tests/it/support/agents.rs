//! The tools a Task's agent starts other agents with, called the way its
//! Harness would (ADR 0326), and what the Task's history says of an agent.

use concierge_client::{Entry, EntryKind, TaskStatus, Update};
use concierge_core::Harness as TaskHarness;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::{HANDSHAKE, Harness};

/// The server's name, as every Harness knows it.
pub(crate) const SERVER: &str = "concierge-agents";

/// The user's message, and the start of the turn it begins.
const MESSAGE: &str =
    "<\n> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// A turn for one message that Claude answers with "Heard".
pub(crate) const HEARD: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m-heard","content":[{"type":"text","text":"Heard"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Heard","session_id":"{{session_id}}"}
"#;

/// A `claude` that takes its work and never answers.
pub(crate) fn never_answers() -> String {
    format!("{HANDSHAKE}{MESSAGE}")
}

/// Claude's call `call` of the tool `tool` of Concierge's server.
pub(crate) fn calls(call: &str, tool: &str, arguments: &Value) -> String {
    let message = json!({
        "type": "assistant",
        "message": {"id": format!("m-{call}"), "content": [{
            "type": "tool_use", "id": call, "name": format!("mcp__{SERVER}__{tool}"),
            "input": arguments,
        }]},
        "session_id": "{{session_id}}",
        "parent_tool_use_id": null,
    });
    format!("> {message}\n")
}

/// The result `text` of Claude's call `call`, as an error when it `failed`.
pub(crate) fn answered(call: &str, text: &str, failed: bool) -> String {
    let message = json!({
        "type": "user",
        "message": {"role": "user", "content": [{
            "type": "tool_result", "tool_use_id": call, "content": text, "is_error": failed,
        }]},
        "session_id": "{{session_id}}",
        "parent_tool_use_id": null,
    });
    format!("> {message}\n")
}

/// The end of Claude's turn.
const TURN_ENDS: &str = r#"> {"type":"result","subtype":"success","is_error":false,"result":"started","session_id":"{{session_id}}"}
"#;

/// A turn of Claude's in which it makes `steps`.
pub(crate) fn turn_of(steps: &[String]) -> String {
    format!("{MESSAGE}{}{TURN_ENDS}", steps.concat())
}

/// A `claude` whose first turn is made of `steps`, and that answers the
/// messages after it with "Heard".
pub(crate) fn claude_making(steps: &[String]) -> String {
    format!("{HANDSHAKE}{}{}", turn_of(steps), HEARD.repeat(6))
}

/// The server one running Harness was given, and its token.
#[derive(Debug, Clone)]
pub(crate) struct Tools {
    address: String,
    authorization: String,
}

impl Tools {
    /// What the last `claude` of `harness` was given.
    pub(crate) fn of_claude(harness: &Harness) -> Self {
        let server = harness.mcp_servers().remove(SERVER).unwrap();
        let token = harness.lines("agents-tokens").pop().unwrap();
        Self::at(&server["url"], format!("Bearer {token}"))
    }

    /// The server at `url`, reached with `authorization`.
    pub(crate) fn at(url: &Value, authorization: String) -> Self {
        let address = url
            .as_str()
            .and_then(|url| url.strip_prefix("http://")?.strip_suffix("/mcp"))
            .unwrap_or_else(|| panic!("not the server's address: {url}"));
        Self {
            address: address.to_owned(),
            authorization,
        }
    }

    /// Calls `tool` with `arguments`. Returns what it said, or why it did
    /// nothing.
    pub(crate) async fn call(&self, tool: &str, arguments: &Value) -> Result<String, String> {
        let (status, answer) = self
            .post(&json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": tool, "arguments": arguments},
            }))
            .await;
        assert_eq!(status, 200, "{answer}");
        let result = &answer["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("not a tool's answer: {answer}"))
            .to_owned();
        if result["isError"] == true {
            Err(text)
        } else {
            Ok(text)
        }
    }

    /// Sends `message` to the server. Returns the HTTP status and the answer,
    /// null when there is none.
    pub(crate) async fn post(&self, message: &Value) -> (u16, Value) {
        let body = message.to_string();
        let request = format!(
            "POST /mcp HTTP/1.1\r\nHost: {}\r\nAuthorization: {}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.address,
            self.authorization,
            body.len()
        );
        let mut stream = TcpStream::connect(&self.address).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }
}

/// What `start_agent` is called with for an agent on `harness`.
pub(crate) fn brief(harness: TaskHarness, description: &str) -> Value {
    json!({
        "description": description, "prompt": "Do your part", "harness": harness.word(),
    })
}

/// A row of an agent in a Task's history.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) harness: TaskHarness,
    pub(crate) model: Option<String>,
    pub(crate) description: String,
    /// Its answer, and whether it failed; `None` while it works and for one
    /// that was stopped.
    pub(crate) result: Option<(String, bool)>,
    /// What it wrote.
    pub(crate) said: Vec<String>,
}

/// The row of the agent that `call` started, as `entries` have it, newest or
/// oldest first. `None` when it started none.
pub(crate) fn row(entries: &[Entry], call: &str) -> Option<Row> {
    let (harness, model, description) = entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::AgentStarted {
            call: started,
            harness,
            model,
            description,
        } if started == call => Some((*harness, model.clone(), description.clone())),
        _ => None,
    })?;
    let result = entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::ToolResult {
            call: answered,
            output,
            failed,
            ..
        } if answered == call => Some((output.clone(), *failed)),
        _ => None,
    });
    let said = entries
        .iter()
        .filter(|entry| entry.subagent.as_deref() == Some(call))
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    Some(Row {
        harness,
        model,
        description,
        result,
        said,
    })
}

/// Whether `update` records the tool call `call`.
pub(crate) fn is_call(call: &str) -> impl Fn(&Update) -> bool {
    move |update| {
        matches!(update, Update::Entry { entry }
            if matches!(&entry.kind, EntryKind::ToolCall { call: made, .. } if made == call))
    }
}

/// Whether `update` says that the Subagents that `calls` started run, and no
/// other.
pub(crate) fn runs(calls: &[&str]) -> impl Fn(&Update) -> bool {
    move |update| {
        matches!(update, Update::SubagentsChanged { running }
            if running.iter().map(|each| each.call.as_str()).eq(calls.iter().copied()))
    }
}

/// Whether `update` says the Task went idle.
pub(crate) fn idle(update: &Update) -> bool {
    matches!(
        update,
        Update::Status {
            status: TaskStatus::Idle
        }
    )
}
