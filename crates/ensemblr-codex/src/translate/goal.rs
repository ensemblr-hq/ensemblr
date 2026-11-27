//! Codex's native goal fields.

use ensemblr_harness::{Goal, GoalStatus};
use serde_json::Value;

/// Reads a Codex goal from `value`, preserving an unfamiliar status.
pub(super) fn read(value: &Value) -> Option<Goal> {
    let status = match value.get("status")?.as_str()? {
        "active" => GoalStatus::Active,
        "paused" => GoalStatus::Paused,
        "blocked" => GoalStatus::Blocked,
        "usageLimited" => GoalStatus::UsageLimited,
        "budgetLimited" => GoalStatus::BudgetLimited,
        "complete" => GoalStatus::Complete,
        other => GoalStatus::Other(other.to_owned()),
    };
    Some(Goal {
        objective: value.get("objective")?.as_str()?.to_owned(),
        status,
        iterations: None,
        last_reason: None,
        tokens_used: value.get("tokensUsed").and_then(Value::as_u64),
        token_budget: value.get("tokenBudget").and_then(Value::as_u64),
        elapsed_secs: value.get("timeUsedSeconds").and_then(Value::as_u64),
    })
}
