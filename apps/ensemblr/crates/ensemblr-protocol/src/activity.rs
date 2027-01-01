//! The live background work and goal a Session reports.

use ensemblr_core::failure::FailureDetail;
use serde::{Deserialize, Serialize};

pub use ensemblr_core::harness_activity::{
    BackgroundKind, BackgroundOutput, BackgroundStatus, BackgroundTask, Goal as GoalView,
    GoalCapability, GoalChange, GoalStatus, SessionCapabilities, TaskUsage,
};

/// Activity marks for a Session's chat tab and Agents row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityBrief {
    /// The number of live background tasks.
    pub background: u16,
    /// The last confirmed goal status, if any.
    pub goal: Option<GoalStatus>,
    /// The Harness lost contact and the last reported activity may have changed.
    pub stale: bool,
}

impl ActivityBrief {
    /// A Session with no reported activity.
    pub const EMPTY: Self = Self {
        background: 0,
        goal: None,
        stale: false,
    };
}

/// The full current activity for a Session's subscribers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionActivity {
    /// The last goal confirmed by the Harness.
    pub goal: Option<GoalView>,
    /// Background tasks known to the daemon.
    pub background: Vec<BackgroundTaskView>,
    /// The tool calls whose shell commands hold the turn and can move to the
    /// background: what `MoveToBackground` takes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foreground_calls: Vec<String>,
    /// The activity operations supported for this Session.
    pub capabilities: SessionCapabilities,
    /// The Harness lost contact and the last reported activity may have changed.
    pub stale: bool,
    /// The current transient status, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<LiveStatus>,
}

/// What the Harness is doing while a turn runs without new model output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LiveStatus {
    /// The Harness is retrying a request.
    Retrying {
        /// The current attempt, if reported.
        #[serde(default)]
        attempt: Option<u32>,
        /// The maximum attempts, if reported.
        #[serde(default)]
        max_attempts: Option<u32>,
        /// The time of the next attempt in milliseconds since the Unix epoch.
        #[serde(default)]
        next_at: Option<i64>,
        /// The most recent error, if reported.
        #[serde(default)]
        detail: Option<FailureDetail>,
    },
    /// The Harness is compacting its context.
    Compacting,
    /// The Harness has gone silent during a turn.
    Unresponsive {
        /// The time of the last Harness event in milliseconds since the Unix epoch.
        since: i64,
    },
}

/// A background task and the daemon's latest stop problem, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundTaskView {
    /// Opaque token for this run in this Harness attachment.
    pub run: String,
    /// The last known task details.
    #[serde(flatten)]
    pub task: BackgroundTask,
    /// Why the stop did not finish, or why its outcome is unknown.
    pub stop_problem: Option<StopProblem>,
}

/// Why a request to stop one task did not settle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopProblem {
    /// The Harness declined to stop the task.
    Refused,
    /// The Harness did not confirm a stop outcome. A later snapshot can settle it.
    OutcomeUnknown,
}
