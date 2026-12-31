//! The lines `codex app-server` reads and writes: JSON-RPC 2.0 messages,
//! one per line, without the `"jsonrpc"` field. Requests are
//! `{id, method, params}`, answers `{id, result}` or `{id, error}`, and
//! notifications `{method, params}`.

use serde_json::{Value, json};

/// A message from Codex, sorted by who handles it.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// The answer to a request this side sent: its result, or the error's
    /// message.
    Response {
        /// The request's id.
        id: Value,
        /// What it came to.
        outcome: Result<Value, RpcError>,
    },
    /// Codex asks this side something and waits for the answer.
    Request {
        /// What to answer it under.
        id: Value,
        /// What it asks, such as `item/commandExecution/requestApproval`.
        method: String,
        /// Its parameters.
        params: Value,
    },
    /// Codex says something and waits for nothing.
    Notification {
        /// What it says, such as `item/started`.
        method: String,
        /// Its parameters.
        params: Value,
    },
}

/// A JSON-RPC error with its original code and diagnostic.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: Option<i64>,
    pub message: String,
    /// Structured error details, or null when omitted.
    pub data: Value,
}

/// Sorts one line Codex wrote, or `None` when it isn't a JSON-RPC message.
pub fn parse(line: &str) -> Option<Incoming> {
    let Value::Object(mut message) = serde_json::from_str(line).ok()? else {
        return None;
    };
    let params = message.remove("params").unwrap_or(Value::Null);
    let method = message
        .get("method")
        .and_then(Value::as_str)
        .map(str::to_owned);
    match (message.remove("id"), method) {
        (Some(id), Some(method)) => Some(Incoming::Request { id, method, params }),
        (None, Some(method)) => Some(Incoming::Notification { method, params }),
        (Some(id), None) => {
            let outcome = match message.remove("error") {
                Some(error) => Err(RpcError {
                    code: error.get("code").and_then(Value::as_i64),
                    message: error
                        .get("message")
                        .and_then(Value::as_str)
                        .map_or_else(|| error.to_string(), str::to_owned),
                    data: error.get("data").cloned().unwrap_or(Value::Null),
                }),
                None => Ok(message.remove("result").unwrap_or(Value::Null)),
            };
            Some(Incoming::Response { id, outcome })
        }
        (None, None) => None,
    }
}

/// A request this side sends.
#[must_use]
pub fn request(id: u64, method: &str, params: Value) -> Value {
    object([
        ("id", id.into()),
        ("method", method.into()),
        ("params", params),
    ])
}

/// A notification this side sends.
#[must_use]
pub fn notification(method: &str) -> Value {
    json!({"method": method})
}

/// The answer to Codex's request `id`.
#[must_use]
pub fn reply(id: &Value, result: Value) -> Value {
    object([("id", id.clone()), ("result", result)])
}

/// Builds a JSON object from the supplied named fields.
fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// JSON-RPC's code for a method the other side doesn't have.
pub const METHOD_NOT_FOUND: i64 = -32601;

/// Turns Codex's request `id` down with `message`.
#[must_use]
pub fn error_reply(id: &Value, code: i64, message: &str) -> Value {
    json!({"id": id, "error": {"code": code, "message": message}})
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Incoming, RpcError, parse};

    #[test]
    fn lines_sort_into_responses_requests_and_notifications() {
        assert_eq!(
            parse(r#"{"id":3,"result":{"ok":true}}"#),
            Some(Incoming::Response {
                id: json!(3),
                outcome: Ok(json!({"ok": true})),
            })
        );
        assert_eq!(
            parse(r#"{"id":4,"error":{"code":-32600,"message":"no such thread"}}"#),
            Some(Incoming::Response {
                id: json!(4),
                outcome: Err(RpcError {
                    code: Some(-32600),
                    message: "no such thread".to_owned(),
                    data: serde_json::Value::Null,
                }),
            })
        );
        assert_eq!(
            parse(r#"{"id":0,"method":"item/fileChange/requestApproval","params":{"itemId":"x"}}"#),
            Some(Incoming::Request {
                id: json!(0),
                method: "item/fileChange/requestApproval".to_owned(),
                params: json!({"itemId": "x"}),
            })
        );
        assert_eq!(
            parse(r#"{"method":"turn/started","params":{"threadId":"t"}}"#),
            Some(Incoming::Notification {
                method: "turn/started".to_owned(),
                params: json!({"threadId": "t"}),
            })
        );
        assert_eq!(parse("not json"), None);
        assert_eq!(parse("[1]"), None);
        assert_eq!(parse("{}"), None);
    }
}
