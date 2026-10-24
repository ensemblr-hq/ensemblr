//! A Session's timeline: what it said and did, entry by entry. The daemon
//! keeps it in a local table (`timeline`, never synced: phase 6 Q4) and
//! sends it to clients; text still being written is never an entry, only
//! a live block on the wire (ADR 0108).
//!
//! Phase 5 seeds these kinds; phase 6 refines them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// An entry's place in its Session's timeline, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TimelineSeq(pub u64);

/// One entry of a Session's timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntry {
    /// Its place.
    pub seq: TimelineSeq,
    /// The turn it belongs to, from 1: each prompt starts one.
    pub turn: u32,
    /// When the daemon recorded it, in milliseconds since the Unix epoch.
    pub at: i64,
    /// The Subagent call it came from, for a Subagent's own work.
    pub parent_call: Option<String>,
    /// What it is.
    pub kind: EntryKind,
}

/// What an entry is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EntryKind {
    /// What the user sent.
    UserPrompt {
        /// The prompt.
        text: String,
    },
    /// A finished block of the answer.
    Text {
        /// The text.
        text: String,
    },
    /// A finished thinking block.
    Thinking {
        /// The thinking.
        text: String,
    },
    /// A tool call, with its whole input.
    ToolCall {
        /// The call's id, as the Harness gave it.
        call: String,
        /// The tool.
        tool: String,
        /// Its input.
        input: Value,
    },
    /// A tool call's result.
    ToolResult {
        /// The call's id.
        call: String,
        /// What it returned, cut to [`TOOL_OUTPUT_MAX`] bytes.
        output: String,
        /// Whether it failed or was refused.
        is_error: bool,
        /// Whether `output` was cut.
        truncated: bool,
    },
    /// A Subagent started, from the call that launched it.
    SubagentStarted {
        /// The launching call's id.
        call: String,
        /// What it was asked to do.
        description: String,
    },
    /// A Subagent ended.
    SubagentEnded {
        /// The launching call's id.
        call: String,
        /// How.
        outcome: SubagentOutcome,
        /// What it reported.
        summary: String,
    },
    /// The agent's task list, as it last wrote it.
    TaskList {
        /// The tasks, in order.
        items: Vec<TaskItem>,
    },
    /// The Harness asks before running a tool. Phase 5 never answers;
    /// phase 6 does.
    ApprovalRequested {
        /// The request's id.
        request: String,
        /// The tool.
        tool: String,
        /// Its input.
        input: Value,
    },
    /// The Harness withdrew its request.
    ApprovalWithdrawn {
        /// The request's id.
        request: String,
    },
    /// The turn failed, or was interrupted.
    Failure {
        /// Why.
        failure: TurnFailure,
    },
}

/// The most of a tool's output an entry keeps, in bytes (16 KiB). Cut on a
/// character boundary.
pub const TOOL_OUTPUT_MAX: usize = 16 * 1024;

impl EntryKind {
    /// The code the `timeline` table's `kind` column holds: the serde tag.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UserPrompt { .. } => "user_prompt",
            Self::Text { .. } => "text",
            Self::Thinking { .. } => "thinking",
            Self::ToolCall { .. } => "tool_call",
            Self::ToolResult { .. } => "tool_result",
            Self::SubagentStarted { .. } => "subagent_started",
            Self::SubagentEnded { .. } => "subagent_ended",
            Self::TaskList { .. } => "task_list",
            Self::ApprovalRequested { .. } => "approval_requested",
            Self::ApprovalWithdrawn { .. } => "approval_withdrawn",
            Self::Failure { .. } => "failure",
        }
    }
}

/// How a Subagent ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubagentOutcome {
    /// It finished.
    Completed,
    /// It was stopped.
    Stopped,
    /// It failed.
    Failed,
}

/// One task of a task list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskItem {
    /// What it is.
    pub content: String,
    /// Where it stands.
    pub status: TaskStatus,
    /// What the agent shows while it works on it, "Writing the parser".
    pub active_form: String,
}

/// Where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    /// Not started.
    Pending,
    /// Under way.
    InProgress,
    /// Done.
    Completed,
}

/// Why a turn failed: a code with its arguments (ADR 0115).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum TurnFailure {
    /// The Harness hit its provider's rate limit.
    RateLimit {
        /// When it resets, in milliseconds since the Unix epoch, once
        /// known.
        resets_at: Option<i64>,
    },
    /// The model refused.
    Refusal,
    /// The Harness's process exited without ending the turn.
    Crash {
        /// Its exit code, or `None` if a signal ended it.
        exit: Option<i32>,
    },
    /// The Harness lost its connection to its provider.
    Disconnected,
    /// The provider account can't pay for it.
    Billing,
    /// The user stopped the turn.
    Interrupted,
    /// The Harness isn't signed in.
    NotSignedIn,
    /// Something else.
    Other,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{EntryKind, TimelineEntry, TimelineSeq, TurnFailure};

    #[test]
    fn an_entry_is_written_with_its_kind_tagged_by_type() {
        let entry = TimelineEntry {
            seq: TimelineSeq(3),
            turn: 1,
            at: 1_700_000_000_000,
            parent_call: Some("call-2".to_owned()),
            kind: EntryKind::Failure {
                failure: TurnFailure::Crash { exit: Some(101) },
            },
        };

        let json = serde_json::to_value(&entry).unwrap();

        assert_eq!(
            json,
            json!({
                "seq": 3, "turn": 1, "at": 1_700_000_000_000_i64, "parent_call": "call-2",
                "kind": {"type": "failure", "failure": {"code": "crash", "exit": 101}},
            })
        );
        assert_eq!(json["kind"]["type"], entry.kind.code());
        assert_eq!(
            serde_json::from_value::<TimelineEntry>(json).unwrap(),
            entry
        );
    }
}
