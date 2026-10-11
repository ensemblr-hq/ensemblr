//! Work Claude Code runs beside the conversation: a Subagent, or a shell
//! command left running in the background. Claude Code calls each a task;
//! it is not a Concierge Task.
//!
//! Shapes recorded live against Claude Code 2.1.296. Every `Agent` call
//! starts its Subagent in the background: the call's result arrives at
//! once and only says so ([`UserMessage::launched_in_background`]), the
//! Subagent's own messages carry the call as their `parent_tool_use_id`,
//! and a `task_notification` says how it ended, by which time Claude's
//! turn may long be over. Claude Code then starts a turn by itself, with
//! no message from the user, to hand Claude the result.
//!
//! [`UserMessage::launched_in_background`]: super::UserMessage::launched_in_background

use serde::Deserialize;
use serde_json::{Map, Value};

/// The names a call that starts a Subagent goes by: Claude Code 2.1.29x
/// calls the tool `Agent` in its calls and `Task` in its `init`, the name
/// older releases used for both.
const SUBAGENT_TOOLS: [&str; 2] = ["Agent", "Task"];

/// What Claude Code calls a Subagent's work in its `task_type`.
const SUBAGENT_KIND: &str = "local_agent";

/// Whether a call of `tool` starts a Subagent.
#[must_use]
pub fn starts_subagent(tool: &str) -> bool {
    SUBAGENT_TOOLS.contains(&tool)
}

/// News about work Claude Code runs beside the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Background {
    /// It started: the `system` message with subtype `task_started`.
    Started(BackgroundStarted),
    /// It ended: the `system` message with subtype `task_notification`.
    Ended(BackgroundEnded),
}

/// Work Claude Code started beside the conversation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BackgroundStarted {
    /// Claude Code's id for it, which
    /// [`Session::stop_background`](crate::Session::stop_background) takes.
    #[serde(rename = "task_id")]
    pub id: String,
    /// The tool call that started it: for a Subagent, the `Agent` call
    /// its messages name as their parent.
    #[serde(rename = "tool_use_id")]
    pub call: String,
    /// What kind of work it is, in Claude Code's words: `local_agent` for
    /// a Subagent, `local_bash` for a shell command.
    #[serde(default, rename = "task_type")]
    pub kind: String,
    /// What it does, in a few words.
    #[serde(default)]
    pub description: String,
    /// Everything else in the message, such as a Subagent's prompt.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl BackgroundStarted {
    /// Whether the work is a Subagent.
    #[must_use]
    pub fn is_subagent(&self) -> bool {
        self.kind == SUBAGENT_KIND
    }
}

/// Work beside the conversation ended.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BackgroundEnded {
    /// Claude Code's id for it, as [`BackgroundStarted::id`].
    #[serde(rename = "task_id")]
    pub id: String,
    /// The tool call that started it, as [`BackgroundStarted::call`].
    #[serde(rename = "tool_use_id")]
    pub call: String,
    /// How it ended.
    #[serde(rename = "status")]
    pub outcome: BackgroundOutcome,
    /// What it came to: a Subagent's final answer once it completed, and
    /// only its description once it was stopped.
    #[serde(default)]
    pub summary: String,
    /// Everything else in the message, such as the tokens it used.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// How work beside the conversation ended.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum BackgroundOutcome {
    /// It finished.
    Completed,
    /// Someone stopped it: the user, or Claude.
    Stopped,
    /// It failed.
    Failed,
    /// Anything else, under the name the CLI gave it.
    Other(String),
}

impl From<String> for BackgroundOutcome {
    fn from(name: String) -> Self {
        match name.as_str() {
            "completed" => Self::Completed,
            // `task_updated` says `killed` where the notification says
            // `stopped`; either means the same.
            "stopped" | "killed" => Self::Stopped,
            "failed" => Self::Failed,
            _ => Self::Other(name),
        }
    }
}
