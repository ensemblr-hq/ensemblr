//! Activity fixtures for the fake daemon's responders.

use ensemblr_client::{
    BackgroundKind, BackgroundOutput, BackgroundStatus, BackgroundTask, BackgroundTaskView,
    GoalCapability, GoalStatus, GoalView, SessionCapabilities, TaskUsage,
};
use serde_json::{Value, json};

use crate::model::chat::activity::Activity;

/// The Harness's capabilities when it offers native activity operations.
const CAPABILITIES: SessionCapabilities = SessionCapabilities {
    goal_budget: true,
    goal: GoalCapability::Native,
    stop_background: true,
    move_to_background: false,
    read_output: true,
    interrupt_spares_background: true,
};

/// A Session with a native goal in the requested `status`.
pub(crate) fn goal(status: GoalStatus) -> Activity {
    Activity {
        goal: Some(GoalView {
            objective: "Review the parser and fix edge cases".to_owned(),
            status,
            iterations: None,
            last_reason: None,
            tokens_used: Some(1_200),
            token_budget: Some(10_000),
            elapsed_secs: Some(32),
        }),
        capabilities: CAPABILITIES,
        ..Activity::default()
    }
}

/// A Session with `count` background tasks cycling through Harness kinds.
pub(crate) fn tasks(count: usize) -> Activity {
    let kinds = [
        BackgroundKind::Shell,
        BackgroundKind::Subagent,
        BackgroundKind::Monitor,
        BackgroundKind::Workflow,
        BackgroundKind::McpTask,
        BackgroundKind::Other("remote".to_owned()),
    ];
    Activity {
        background: (0..count)
            .map(|index| {
                let kind = kinds[index % kinds.len()].clone();
                let shell = kind == BackgroundKind::Shell;
                let subagent = kind == BackgroundKind::Subagent;
                BackgroundTaskView {
                    run: format!("run-{index}"),
                    task: BackgroundTask {
                        id: format!("task-{index}"),
                        run_id: None,
                        call: subagent.then(|| format!("call-{index}")),
                        kind,
                        description: if shell {
                            "Run parser tests"
                        } else {
                            "Review parser logs"
                        }
                        .to_owned(),
                        command: shell.then(|| "cargo test parser".to_owned()),
                        started_at: Some(1_700_000_000_000),
                        status: if subagent {
                            BackgroundStatus::Paused
                        } else {
                            BackgroundStatus::Running
                        },
                        usage: Some(TaskUsage {
                            tokens: 100,
                            tool_uses: 2,
                            duration_ms: 400,
                        }),
                        last_tool: subagent.then(|| "Read".to_owned()),
                        summary: Some("Checked configuration".to_owned()),
                        can_stop: !subagent,
                        has_output: shell,
                    },
                    stop_problem: None,
                }
            })
            .collect(),
        capabilities: CAPABILITIES,
        ..Activity::default()
    }
}

/// The last reported activity after a Session lost contact with its Harness.
pub(crate) fn stale() -> Activity {
    Activity {
        stale: true,
        ..tasks(3)
    }
}

/// A short output tail with the whole output retained.
pub(crate) fn short_output() -> BackgroundOutput {
    let text = "running 1 test\nparser: ok\n".to_owned();
    BackgroundOutput {
        total_bytes: text.len() as u64,
        text,
        truncated: false,
    }
}

/// The fake daemon's successful outcome for a `ReadBackgroundOutput` request.
pub(crate) fn output_reply(output: &BackgroundOutput) -> Value {
    json!({"ok": {
        "type": "background_output",
        "text": output.text,
        "total_bytes": output.total_bytes,
        "truncated": output.truncated,
    }})
}
