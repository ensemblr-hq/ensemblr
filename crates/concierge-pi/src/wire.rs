//! The records `pi --mode rpc` reads and writes, one JSON object per line.
//!
//! Commands are `{id, type, ...}` and their answers `{id, type: "response",
//! command, success, data | error}`. Events are `{type, ...}` with no id.
//! An extension asks through `{type: "extension_ui_request", id, method,
//! ...}`; a dialog (`select`, `confirm`, `input`, `editor`) waits for an
//! `extension_ui_response` under the same id, the other methods wait for
//! nothing.

use serde_json::{Map, Value, json};

/// The title of the dialog Concierge's extension asks permission with.
pub(crate) const PERMISSION_TITLE: &str = "concierge:permission";

/// The title of the dialog Concierge's extension asks Questions with.
pub(crate) const QUESTION_TITLE: &str = "concierge:question";

/// A record from Pi, sorted by who handles it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Incoming {
    /// The answer to a command this side sent: its data, or the error.
    Response {
        /// The command's id; `None` for a line Pi couldn't parse.
        id: Option<String>,
        /// Which command it answers, such as `prompt`.
        command: String,
        /// What it came to.
        outcome: Result<Value, String>,
    },
    /// An extension's dialog, which waits for an answer under `id`.
    Dialog {
        /// What to answer it under.
        id: String,
        /// `select`, `confirm`, `input` or `editor`.
        method: String,
        /// Its title: Concierge's own start `concierge:`.
        title: String,
        /// The text an `input` dialog shows greyed out: Concierge's
        /// extension puts its JSON there.
        placeholder: String,
    },
    /// An extension's request that waits for nothing, such as `notify`.
    Notice {
        /// Its method.
        method: String,
    },
    /// Something happened in the session, such as `message_end`.
    Event {
        /// Its `type`.
        kind: String,
        /// The whole record.
        record: Value,
    },
}

/// Methods of an extension request that wait for an answer.
const DIALOG_METHODS: [&str; 4] = ["select", "confirm", "input", "editor"];

/// Sorts one line Pi wrote, or `None` when it isn't a record.
pub(crate) fn parse(line: &str) -> Option<Incoming> {
    let record: Value = serde_json::from_str(line).ok()?;
    let kind = record.get("type").and_then(Value::as_str)?.to_owned();
    let text = |field: &str| {
        record
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    match kind.as_str() {
        "response" => {
            let outcome = if record.get("success").and_then(Value::as_bool) == Some(true) {
                Ok(record.get("data").cloned().unwrap_or(Value::Null))
            } else {
                Err(record
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Pi refused the command")
                    .to_owned())
            };
            Some(Incoming::Response {
                id: record.get("id").and_then(Value::as_str).map(str::to_owned),
                command: text("command"),
                outcome,
            })
        }
        "extension_ui_request" => {
            let method = text("method");
            if DIALOG_METHODS.contains(&method.as_str()) {
                Some(Incoming::Dialog {
                    id: text("id"),
                    method,
                    title: text("title"),
                    placeholder: text("placeholder"),
                })
            } else {
                Some(Incoming::Notice { method })
            }
        }
        _ => Some(Incoming::Event { kind, record }),
    }
}

/// Whether a dialog is one of Concierge's extension's, which the session
/// answers; anything else is dismissed at once.
pub(crate) fn is_concierges(method: &str, title: &str) -> bool {
    method == "input" && (title == PERMISSION_TITLE || title == QUESTION_TITLE)
}

/// A command this side sends: `fields` with the id and type added.
pub(crate) fn command(id: &str, kind: &str, fields: Value) -> Value {
    let mut command = match fields {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    command.insert("id".to_owned(), id.into());
    command.insert("type".to_owned(), kind.into());
    Value::Object(command)
}

/// Answers the dialog `id` with `value`, which the extension reads as
/// JSON.
pub(crate) fn answer(id: &str, value: &Value) -> Value {
    json!({"type": "extension_ui_response", "id": id, "value": value.to_string()})
}

/// Dismisses the dialog `id`.
pub(crate) fn dismiss(id: &str) -> Value {
    json!({"type": "extension_ui_response", "id": id, "cancelled": true})
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Incoming, answer, command, is_concierges, parse};

    #[test]
    fn lines_sort_into_responses_dialogs_notices_and_events() {
        assert_eq!(
            parse(
                r#"{"id":"1","type":"response","command":"prompt","success":true,"data":{"disposition":"started"}}"#
            ),
            Some(Incoming::Response {
                id: Some("1".to_owned()),
                command: "prompt".to_owned(),
                outcome: Ok(json!({"disposition": "started"})),
            })
        );
        assert_eq!(
            parse(r#"{"type":"response","command":"parse","success":false,"error":"bad"}"#),
            Some(Incoming::Response {
                id: None,
                command: "parse".to_owned(),
                outcome: Err("bad".to_owned()),
            })
        );
        assert_eq!(
            parse(
                r#"{"type":"extension_ui_request","id":"u","method":"input","title":"concierge:permission","placeholder":"{}"}"#
            ),
            Some(Incoming::Dialog {
                id: "u".to_owned(),
                method: "input".to_owned(),
                title: "concierge:permission".to_owned(),
                placeholder: "{}".to_owned(),
            })
        );
        assert_eq!(
            parse(r#"{"type":"extension_ui_request","id":"n","method":"notify","message":"hi"}"#),
            Some(Incoming::Notice {
                method: "notify".to_owned()
            })
        );
        assert_eq!(
            parse(r#"{"type":"agent_settled","aborted":false}"#),
            Some(Incoming::Event {
                kind: "agent_settled".to_owned(),
                record: json!({"type": "agent_settled", "aborted": false}),
            })
        );
        assert_eq!(parse("not json"), None);
        assert_eq!(parse("{}"), None);
    }

    #[test]
    fn only_concierges_input_dialogs_are_its_own() {
        assert!(is_concierges("input", "concierge:permission"));
        assert!(is_concierges("input", "concierge:question"));
        assert!(!is_concierges("confirm", "concierge:permission"));
        assert!(!is_concierges("input", "Enter a value"));
    }

    #[test]
    fn commands_and_answers_have_pis_shape() {
        assert_eq!(
            command(
                "7",
                "set_model",
                json!({"provider": "mistral", "modelId": "m"})
            ),
            json!({"id": "7", "type": "set_model", "provider": "mistral", "modelId": "m"})
        );
        assert_eq!(
            answer("u", &json!({"behavior": "allow"})),
            json!({"type": "extension_ui_response", "id": "u", "value": "{\"behavior\":\"allow\"}"})
        );
    }
}
