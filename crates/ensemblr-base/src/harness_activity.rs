//! Background work and goals shared by Harness drivers and Ensemblr's wire.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// What a Harness runs beside the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum BackgroundKind {
    /// A Harness Subagent.
    Subagent,
    /// A background shell command.
    Shell,
    /// A monitor.
    Monitor,
    /// A workflow.
    Workflow,
    /// A task managed by an MCP server.
    McpTask,
    /// An unrecognized kind, using the Harness's name.
    Other(String),
}

/// Where a live background task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum BackgroundStatus {
    /// The task is under way.
    Running,
    /// The Harness paused the task.
    Paused,
    /// A stop was requested and the final outcome is pending.
    Stopping,
}

/// Usage the Harness reported for a background task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct TaskUsage {
    /// Tokens used.
    pub tokens: u64,
    /// Number of tool uses.
    pub tool_uses: u64,
    /// Duration in milliseconds.
    pub duration_ms: u64,
}

/// One task in a Harness's live background work.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BackgroundTask {
    /// The Harness run id, when reported.
    #[cfg_attr(feature = "serde", serde(default))]
    pub run_id: Option<String>,
    /// Its id, scoped to the Session.
    pub id: String,
    /// The tool call that launched it, when known.
    pub call: Option<String>,
    /// Its kind.
    pub kind: BackgroundKind,
    /// A short description.
    pub description: String,
    /// Its command line, when known.
    pub command: Option<String>,
    /// When it started, in milliseconds since the Unix epoch.
    pub started_at: Option<i64>,
    /// Its live status.
    pub status: BackgroundStatus,
    /// Its latest reported usage.
    pub usage: Option<TaskUsage>,
    /// Its latest reported tool.
    pub last_tool: Option<String>,
    /// Its latest reported summary.
    pub summary: Option<String>,
    /// The Harness can stop this task individually.
    pub can_stop: bool,
    /// The Harness offers an output tail for this task.
    pub has_output: bool,
}

impl BackgroundTask {
    /// Returns the task's description, or its command when no description was reported.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        [Some(self.description.as_str()), self.command.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|text| !text.is_empty())
    }
}

/// How work beside the conversation ended.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(from = "String", into = "String")
)]
pub enum BackgroundOutcome {
    /// It finished.
    Completed,
    /// It was stopped.
    Stopped,
    /// It failed.
    Failed,
    /// Any other outcome, using the Harness's name.
    Other(String),
}

impl From<String> for BackgroundOutcome {
    /// Interprets the Harness's outcome word, preserving any unknown word.
    fn from(name: String) -> Self {
        match name.as_str() {
            "completed" => Self::Completed,
            "stopped" | "killed" => Self::Stopped,
            "failed" => Self::Failed,
            _ => Self::Other(name),
        }
    }
}

impl From<BackgroundOutcome> for String {
    /// Returns the outcome's canonical word, preserving any unknown word.
    fn from(outcome: BackgroundOutcome) -> Self {
        match outcome {
            BackgroundOutcome::Completed => "completed".to_owned(),
            BackgroundOutcome::Stopped => "stopped".to_owned(),
            BackgroundOutcome::Failed => "failed".to_owned(),
            BackgroundOutcome::Other(name) => name,
        }
    }
}

/// The current plain-text output tail of a background task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BackgroundOutput {
    /// The retained text after stripping control sequences.
    pub text: String,
    /// The total output size in bytes as reported or observed before
    /// truncation. No more than `text` holds when `truncated` and the Harness
    /// doesn't say how much there was.
    pub total_bytes: u64,
    /// Earlier output was dropped from the tail.
    pub truncated: bool,
}

/// The status of the Session's goal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum GoalStatus {
    /// The Harness is pursuing the goal.
    Active,
    /// The goal was paused.
    Paused,
    /// Progress is blocked.
    Blocked,
    /// The Harness reached a usage limit.
    UsageLimited,
    /// The goal reached its token budget.
    BudgetLimited,
    /// The objective was reached.
    Complete,
    /// An unrecognized status, using the Harness's name.
    Other(String),
}

/// A goal confirmed by the Harness and the usage it reported.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Goal {
    /// The objective as reported by the Harness.
    pub objective: String,
    /// Where the goal stands.
    pub status: GoalStatus,
    /// Completed iterations, where reported.
    pub iterations: Option<u32>,
    /// The Harness's latest reason, where reported.
    pub last_reason: Option<String>,
    /// Tokens used, where reported.
    pub tokens_used: Option<u64>,
    /// The goal's token budget, if set and reported.
    pub token_budget: Option<u64>,
    /// Elapsed seconds, where reported.
    pub elapsed_secs: Option<u64>,
}

/// A user request to change the Session's goal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "snake_case")
)]
pub enum GoalChange {
    /// Set or replace the goal.
    Set {
        /// The user's objective.
        objective: String,
        /// The optional token budget for a native goal.
        token_budget: Option<u64>,
    },
    /// Pause the goal.
    Pause,
    /// Resume the goal.
    Resume,
    /// Clear the goal.
    Clear,
}

/// How a Harness lets the Session change its goal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum GoalCapability {
    /// The Harness offers no goal control.
    #[default]
    None,
    /// The Harness accepts goal slash commands as user messages.
    SlashCommand,
    /// The Harness offers native goal operations.
    Native,
}

/// Activity operations the running Harness supports in this Session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each capability is an independent operation a Harness supports"
)]
pub struct SessionCapabilities {
    /// How the goal can change.
    pub goal: GoalCapability,
    /// The Harness accepts a token budget for its native goal.
    #[cfg_attr(feature = "serde", serde(default))]
    pub goal_budget: bool,
    /// The Harness can stop background tasks individually.
    pub stop_background: bool,
    /// The Harness can move a shell command that holds the turn to the background.
    #[cfg_attr(feature = "serde", serde(default))]
    pub move_to_background: bool,
    /// The Harness can return background output tails.
    pub read_output: bool,
    /// Interrupting the turn leaves background work running.
    pub interrupt_spares_background: bool,
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    #[test]
    fn old_capabilities_keep_later_operations_disabled() {
        let caps: super::SessionCapabilities = serde_json::from_value(serde_json::json!({
            "goal": "native",
            "stop_background": true,
            "read_output": true,
            "interrupt_spares_background": true
        }))
        .unwrap();
        assert!(!caps.goal_budget);
        assert!(!caps.move_to_background);
    }
}
