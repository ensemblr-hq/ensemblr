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

pub use ensemblr_base::harness_activity::{
    BackgroundKind, BackgroundOutcome, BackgroundOutput, BackgroundStatus, BackgroundTask,
    TaskUsage,
};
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

/// News about work a Harness runs beside the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Background {
    /// It started: the `system` message with subtype `task_started`.
    Started(BackgroundStarted),
    /// It ended: the `system` message with subtype `task_notification`.
    Ended(BackgroundEnded),
    /// New progress for a task.
    Progress {
        /// The task's id.
        id: String,
        /// The Harness run id, when reported.
        run_id: Option<String>,
        /// Its latest usage, when reported.
        usage: Option<TaskUsage>,
        /// Its latest tool, when reported.
        last_tool: Option<String>,
        /// Its latest summary, when reported.
        summary: Option<String>,
    },
    /// The Harness changed a task's live status.
    Updated {
        /// The task's id.
        id: String,
        /// The Harness run id, when reported.
        run_id: Option<String>,
        /// Its latest live status, when the patch carries one.
        status: Option<BackgroundStatus>,
        /// Whether the task moved to or from the background.
        is_backgrounded: Option<bool>,
        /// A reported error, if any.
        error: Option<String>,
    },
    /// The Harness's complete list of live background tasks.
    Snapshot(Vec<BackgroundTask>),
}

/// Work the Harness started, even if it initially blocks its launching call.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BackgroundStarted {
    /// Claude Code's id for it, which
    /// [`Session::stop_background`](crate::Session::stop_background) takes.
    #[serde(rename = "task_id")]
    pub id: String,
    /// The Harness run id, when reported.
    pub run_id: Option<String>,
    /// The tool call that started it: for a Subagent, the `Agent` call
    /// its messages name as their parent.
    #[serde(rename = "tool_use_id")]
    pub call: Option<String>,
    /// What kind of work it is, in Claude Code's words: `local_agent` for
    /// a Subagent, `local_bash` for a shell command.
    #[serde(default, rename = "task_type")]
    pub kind: String,
    /// Whether the Harness started it in the background, when reported.
    pub is_backgrounded: Option<bool>,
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

/// The kind of background work a Harness's task type names: `raw` is Claude
/// Code's spelling, such as `local_bash`, or a short alias such as `shell`.
/// An unknown one is kept as [`BackgroundKind::Other`].
#[must_use]
pub fn background_kind(raw: &str) -> BackgroundKind {
    match raw {
        "local_agent" | "subagent" => BackgroundKind::Subagent,
        "local_bash" | "shell" => BackgroundKind::Shell,
        "local_monitor" | "monitor" | "monitor_mcp" | "monitor_ws" => BackgroundKind::Monitor,
        "local_workflow" | "workflow" => BackgroundKind::Workflow,
        "mcp_task" => BackgroundKind::McpTask,
        other => BackgroundKind::Other(other.to_owned()),
    }
}

/// Work beside the conversation ended.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BackgroundEnded {
    /// Claude Code's id for it, as [`BackgroundStarted::id`].
    #[serde(rename = "task_id")]
    pub id: String,
    /// The Harness run id, when reported.
    pub run_id: Option<String>,
    /// The tool call that started it, as [`BackgroundStarted::call`].
    #[serde(rename = "tool_use_id")]
    pub call: Option<String>,
    /// How it ended.
    #[serde(rename = "status")]
    pub outcome: BackgroundOutcome,
    /// What it came to: a Subagent's final answer once it completed, and
    /// only its description once it was stopped.
    #[serde(default)]
    pub summary: String,
    /// The exit code of a command, when the Harness reports one. The driver
    /// fills this in, as it does the two fields below.
    #[serde(skip)]
    pub exit_code: Option<i32>,
    /// How long the work ran, in milliseconds, when the Harness reports it.
    #[serde(skip)]
    pub duration_ms: Option<u64>,
    /// What the work printed, when the Harness sends it along with the end.
    #[serde(skip)]
    pub output: Option<BackgroundOutput>,
    /// Everything else in the message, such as the tokens it used.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
