//! Activity fixtures for the fake daemon's responders.

use ensemblr_client::{
    BackgroundKind, BackgroundOutput, BackgroundStatus, BackgroundTask, BackgroundTaskView,
    GoalCapability, GoalStatus, GoalView, SessionCapabilities, TaskUsage,
};
use serde_json::{Value, json};

use crate::model::chat::activity::Activity;

/// The number of retained bytes in the cut-output fixture.
const TAIL_BYTES: usize = 8 * 1024;

/// The Harness's capabilities when it offers native activity operations.
const CAPABILITIES: SessionCapabilities = SessionCapabilities {
    goal: GoalCapability::Native,
    stop_background: true,
    read_output: true,
    interrupt_spares_background: true,
};

/// A Session without a goal or background work.
pub(crate) fn no_activity() -> Activity {
    Activity::default()
}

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

/// One shell task waiting for the Harness to confirm its stop.
pub(crate) fn stopping() -> Activity {
    let mut activity = tasks(1);
    activity.background[0].task.status = BackgroundStatus::Stopping;
    activity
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

/// A retained output tail that fills the entire budget and omits older bytes.
pub(crate) fn cut_output() -> BackgroundOutput {
    BackgroundOutput {
        text: "x".repeat(TAIL_BYTES),
        total_bytes: TAIL_BYTES as u64 + 1,
        truncated: true,
    }
}

/// An open task with no output yet.
pub(crate) fn empty_output() -> BackgroundOutput {
    BackgroundOutput::default()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fake_covers_goal_task_and_output_states() {
        assert_eq!(no_activity(), Activity::default());
        for status in [
            GoalStatus::Active,
            GoalStatus::Paused,
            GoalStatus::Blocked,
            GoalStatus::UsageLimited,
            GoalStatus::BudgetLimited,
            GoalStatus::Complete,
            GoalStatus::Other("waiting".to_owned()),
        ] {
            assert_eq!(goal(status.clone()).goal.unwrap().status, status);
        }
        for count in [1, 3, 12] {
            assert_eq!(tasks(count).background.len(), count);
        }
        assert_eq!(
            stopping().background[0].task.status,
            BackgroundStatus::Stopping
        );
        assert!(stale().stale);
        assert_eq!(output_reply(&short_output())["ok"]["truncated"], false);
        assert_eq!(output_reply(&cut_output())["ok"]["truncated"], true);
        assert_eq!(output_reply(&empty_output())["ok"]["text"], "");
    }
}
