//! A Harness asking before it uses a tool, and the user's answer.

use std::fmt;
use std::time::Duration;

use serde_json::{Map, Value};

/// Identifies one permission request within its session. Claude Code picks
/// it; it means nothing outside the process that asked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PermissionRequestId(String);

impl PermissionRequestId {
    /// The id `id`, as the backend that asks picks it. Another backend,
    /// such as Codex's, makes its own ids this way.
    #[must_use]
    pub const fn new(id: String) -> Self {
        Self(id)
    }

    /// The id as Claude Code wrote it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PermissionRequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The key of a [`PermissionRequest::extra`] that names, for a file of a
/// patch, the call that patch came from. Codex runs a patch typed into its
/// shell under the command's own call id.
pub const PATCH_CALL: &str = "patch_call";

/// The key in [`PermissionRequest::extra`] for how many seconds a call had
/// already waited when it was handed on, while its Harness's clock for it ran.
pub const WAITED_SECS: &str = "waited_secs";

/// The key in [`PermissionRequest::extra`] for the call that started the
/// Subagent that asks, from a Harness that gives its Subagents no id.
pub const SUBAGENT_CALL: &str = "subagent_call";

/// Claude wants to use a tool and needs the user's answer first: the
/// control protocol's `can_use_tool` request.
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionRequest {
    /// What to answer it under.
    pub id: PermissionRequestId,
    /// The tool's name, such as `Write` or `mcp__server__tool`.
    pub tool_name: String,
    /// The arguments Claude wants to call it with.
    pub input: Value,
    /// The id of the tool call in the conversation.
    pub tool_use_id: Option<String>,
    /// A name for the tool to show the user.
    pub display_name: Option<String>,
    /// A one-line summary of the call, such as the file it writes.
    pub description: Option<String>,
    /// Why Claude Code asks instead of deciding by itself. It can carry
    /// terminal escape codes, so sanitize it before showing it.
    pub decision_reason: Option<String>,
    /// The path that made Claude Code ask, when a path did.
    pub blocked_path: Option<String>,
    /// The Subagent that asks, by the id Claude Code started it under
    /// ([`BackgroundStarted::id`](crate::BackgroundStarted::id)), or `None`
    /// when Claude asks. A Subagent's request can outlive Claude's turn:
    /// Claude Code doesn't withdraw it when the turn ends.
    pub agent_id: Option<String>,
    /// Everything else in the request, such as Claude Code's suggested
    /// permission rules.
    pub extra: Map<String, Value>,
}

impl PermissionRequest {
    /// How much of `hold`, the time a call may wait for its answer, is left
    /// for this one: what it already waited ([`WAITED_SECS`]) is taken off.
    #[must_use]
    pub fn hold_left(&self, hold: Duration) -> Duration {
        let waited = self.extra.get(WAITED_SECS).and_then(Value::as_u64);
        hold.saturating_sub(Duration::from_secs(waited.unwrap_or(0)))
    }

    /// The call that started the Subagent that asks, when the Harness names
    /// it by that ([`SUBAGENT_CALL`]) and not by [`Self::agent_id`].
    #[must_use]
    pub fn subagent_call(&self) -> Option<&str> {
        self.extra.get(SUBAGENT_CALL).and_then(Value::as_str)
    }
}

/// The user's answer to a [`PermissionRequest`].
#[derive(Debug, Clone, PartialEq)]
pub enum PermissionDecision {
    /// Run the tool.
    Allow {
        /// Arguments to run it with instead of the ones Claude asked for.
        /// `None` runs it as asked.
        updated_input: Option<Value>,
    },
    /// Don't run the tool.
    Deny {
        /// What Claude is told about the refusal.
        message: String,
        /// Whether to stop the whole turn, not just this tool call.
        interrupt: bool,
    },
}

impl PermissionDecision {
    /// Run the tool as Claude asked.
    #[must_use]
    pub const fn allow() -> Self {
        Self::Allow {
            updated_input: None,
        }
    }

    /// Don't run the tool, tell Claude `message`, and let the turn go on.
    #[must_use]
    pub fn deny(message: impl Into<String>) -> Self {
        Self::Deny {
            message: message.into(),
            interrupt: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{Map, Value, json};

    use super::{PermissionRequest, PermissionRequestId, WAITED_SECS};

    #[test]
    fn a_call_that_already_waited_is_held_that_much_shorter() {
        let hour = Duration::from_hours(1);
        for (waited, left) in [
            (None, hour),
            (Some(60), Duration::from_mins(59)),
            (Some(7200), Duration::ZERO),
        ] {
            let extra: Map<String, Value> = waited
                .map(|secs| (WAITED_SECS.to_owned(), json!(secs)))
                .into_iter()
                .collect();
            let request = PermissionRequest {
                id: PermissionRequestId::new("1".to_owned()),
                tool_name: "Bash".to_owned(),
                input: Value::Null,
                tool_use_id: None,
                display_name: None,
                description: None,
                decision_reason: None,
                blocked_path: None,
                agent_id: None,
                extra,
            };

            assert_eq!(request.hold_left(hour), left, "{waited:?}");
        }
    }
}
