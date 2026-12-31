//! Exact wire answers and comparison of the final, untrusted tool input.

use serde_json::{Value, json};
use std::path::Path;

/// The refusal used for unapproved or malformed calls.
pub(super) const UNCHECKED: &str = "This call was not checked, so it did not run.";

/// A validated tool name and object input, kept in Muse's original vocabulary.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Call {
    pub(super) tool: String,
    pub(super) input: Value,
}

impl Call {
    /// Validates `tool` and `input` without trusting missing, empty or mistyped fields.
    pub(super) fn parse(tool: &Value, input: &Value) -> Option<Self> {
        let tool = text(tool)?;
        if !tool
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
            || !input.is_object()
        {
            return None;
        }
        if tool == "bash" || (tool == "monitor" && input.get("command").is_some()) {
            text(input.get("command")?)?;
        } else if tool == "monitor" {
            text(input.get("ws")?)?;
        }
        if tool == "bash"
            && let Some(workdir) = input.get("workdir")
        {
            text(workdir)?;
        }
        Some(Self {
            tool: tool.to_owned(),
            input: input.clone(),
        })
    }

    /// Compares the wire `other` against this approval, accepting only Muse's default workdir.
    pub(super) fn matches(&self, other: &Self, worktree: &Path) -> bool {
        if self.tool != other.tool {
            return false;
        }
        if self.input == other.input {
            return true;
        }
        if self.tool != "bash"
            || self.input.get("workdir").is_some()
            || other.input.get("workdir").and_then(Value::as_str) != worktree.to_str()
        {
            return false;
        }
        let Some(fields) = other.input.as_object() else {
            return false;
        };
        let without_workdir = Value::Object(
            fields
                .iter()
                .filter(|(key, _)| key.as_str() != "workdir")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        );
        self.input == without_workdir
    }
}

/// Returns nonblank, NUL-free text from `value`.
pub(super) fn text(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|text| !text.trim().is_empty() && !text.contains('\0'))
}

/// Builds the sole accepted denial shape, supplying a fallback for an empty `reason`.
pub(super) fn deny(reason: &str) -> Value {
    json!({"answer": "deny", "reason": if reason.trim().is_empty() { UNCHECKED } else { reason }})
}

/// Builds an allowed answer with optional replacement `input`, without extra fields.
pub(super) fn allowed(input: Option<Value>) -> Value {
    match input {
        Some(input) => json!({"answer":"rewrite", "input":input}),
        None => json!({"answer":"continue"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_answer_has_exact_shape() {
        assert_eq!(
            deny("blocked"),
            json!({"answer":"deny", "reason":"blocked"})
        );
        assert_eq!(deny(""), json!({"answer":"deny", "reason":UNCHECKED}));
        assert_eq!(allowed(None), json!({"answer":"continue"}));
        assert_eq!(
            allowed(Some(json!({"command":"true"}))),
            json!({"answer":"rewrite", "input":{"command":"true"}})
        );
    }

    #[test]
    fn compares_json_and_only_the_documented_default_workdir() {
        let call = Call::parse(
            &json!("bash"),
            &json!({"command":"true", "nested":{"a":1,"b":2}}),
        )
        .unwrap();
        for (input, expected) in [
            (json!({"nested":{"b":2,"a":1},"command":"true"}), true),
            (
                json!({"command":"true","nested":{"a":1,"b":2},"workdir":"/work"}),
                true,
            ),
            (
                json!({"command":"true","nested":{"a":1,"b":2},"workdir":"/else"}),
                false,
            ),
            (json!({"command":"false","nested":{"a":1,"b":2}}), false),
        ] {
            let other = Call::parse(&json!("bash"), &input).unwrap();
            assert_eq!(call.matches(&other, Path::new("/work")), expected);
        }
        let with_workdir =
            Call::parse(&json!("bash"), &json!({"command":"true","workdir":"/work"})).unwrap();
        let without = Call::parse(&json!("bash"), &json!({"command":"true"})).unwrap();
        assert!(!with_workdir.matches(&without, Path::new("/work")));
        assert!(!without.matches(
            &Call::parse(&json!("monitor"), &without.input).unwrap(),
            Path::new("/work")
        ));
    }
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn only_bash_can_gain_a_default_workdir() {
        for tool in ["mcp__test__ping", "read_file", "monitor"] {
            let original = Call::parse(&json!(tool), &json!({"command":"true"})).unwrap();
            let changed =
                Call::parse(&json!(tool), &json!({"command":"true", "workdir":"/work"})).unwrap();
            assert!(!original.matches(&changed, Path::new("/work")));
        }
        for workdir in [Value::Null, json!(42), json!({"arbitrary":"argument"})] {
            let input = json!({"workdir":workdir});
            let original = Call::parse(&json!("mcp__test__ping"), &input).unwrap();
            assert!(original.matches(&original, Path::new("/work")));
        }
    }

    #[test]
    fn monitor_supports_a_websocket_without_a_shell_command() {
        let input = json!({"ws":"wss://example.test/events"});
        let call = Call::parse(&json!("monitor"), &input).unwrap();
        assert_eq!(call.input, input);
        assert!(Call::parse(&json!("monitor"), &json!({})).is_none());
        assert!(Call::parse(&json!("monitor"), &json!({"ws":42})).is_none());
    }
}
