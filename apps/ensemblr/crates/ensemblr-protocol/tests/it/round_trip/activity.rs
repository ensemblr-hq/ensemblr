use ensemblr_protocol::{
    ActivityBrief, BackgroundKind, BackgroundOutput, BackgroundStatus, BackgroundTask,
    BackgroundTaskView, GoalCapability, GoalChange, GoalStatus, GoalView, Request, Response,
    SessionActivity, SessionCapabilities, SessionChange, StopProblem, TaskUsage,
};
use serde_json::json;

use super::{round_trip, session};

/// A live activity sample with every nested payload populated.
pub(super) fn activity() -> SessionActivity {
    SessionActivity {
        goal: Some(GoalView {
            objective: "Review the parser".to_owned(),
            status: GoalStatus::Other("waiting".to_owned()),
            iterations: Some(2),
            last_reason: Some("Review edge cases".to_owned()),
            tokens_used: Some(100),
            token_budget: Some(500),
            elapsed_secs: Some(30),
        }),
        background: vec![BackgroundTaskView {
            run: "run-1".to_owned(),
            task: BackgroundTask {
                id: "task-1".to_owned(),
                run_id: None,
                call: Some("call-1".to_owned()),
                kind: BackgroundKind::Shell,
                description: "Run tests".to_owned(),
                command: Some("cargo test".to_owned()),
                started_at: Some(1_700_000_000_000),
                status: BackgroundStatus::Stopping,
                usage: Some(TaskUsage {
                    tokens: 100,
                    tool_uses: 2,
                    duration_ms: 300,
                }),
                last_tool: Some("Bash".to_owned()),
                summary: Some("Building".to_owned()),
                can_stop: true,
                has_output: true,
            },
            stop_problem: Some(StopProblem::OutcomeUnknown),
        }],
        foreground_calls: vec!["call-2".to_owned()],
        capabilities: SessionCapabilities {
            goal_budget: true,
            goal: GoalCapability::Native,
            stop_background: true,
            move_to_background: true,
            read_output: true,
            interrupt_spares_background: true,
        },
        stale: true,
        status: None,
    }
}

#[test]
fn activity_brief_round_trips_with_the_goal_and_stale_marks() {
    let brief = ActivityBrief {
        background: 3,
        goal: Some(GoalStatus::UsageLimited),
        stale: true,
    };
    let json = serde_json::to_value(&brief).unwrap();
    assert_eq!(
        json,
        json!({"background": 3, "goal": "usage_limited", "stale": true})
    );
    assert_eq!(
        serde_json::from_value::<ActivityBrief>(json).unwrap(),
        brief
    );
}

#[test]
fn activity_change_round_trips_with_the_goal_task_and_capabilities() {
    let activity = activity();
    let change = SessionChange::Activity(activity);
    let json = serde_json::to_value(&change).unwrap();
    assert_eq!(json["type"], "activity");
    assert_eq!(json["goal"]["status"], json!({"other": "waiting"}));
    assert_eq!(json["background"][0]["id"], "task-1");
    assert_eq!(json["background"][0]["kind"], "shell");
    assert_eq!(json["background"][0]["status"], "stopping");
    assert_eq!(json["background"][0]["stop_problem"], "outcome_unknown");
    assert_eq!(json["background"][0]["usage"]["duration_ms"], 300);
    assert_eq!(json["foreground_calls"], json!(["call-2"]));
    assert_eq!(json["capabilities"]["goal"], "native");
    assert_eq!(
        serde_json::from_value::<SessionChange>(json).unwrap(),
        change
    );
}

#[test]
fn activity_requests_and_output_use_the_protocol_type_tag() {
    round_trip(
        &Request::StopBackground {
            session: session(),
            task: "task-1".to_owned(),
            run: "run-1".to_owned(),
        },
        "type",
        "stop_background",
    );
    round_trip(
        &Request::MoveToBackground {
            session: session(),
            call: "call-2".to_owned(),
        },
        "type",
        "move_to_background",
    );
    round_trip(
        &Request::ReadBackgroundOutput {
            session: session(),
            task: "task-1".to_owned(),
            run: "run-1".to_owned(),
        },
        "type",
        "read_background_output",
    );
    for (change, tag) in [
        (
            GoalChange::Set {
                objective: "Review the parser".to_owned(),
                token_budget: Some(500),
            },
            "set",
        ),
        (GoalChange::Pause, "pause"),
        (GoalChange::Resume, "resume"),
        (GoalChange::Clear, "clear"),
    ] {
        round_trip(&change, "type", tag);
        round_trip(
            &Request::ChangeGoal {
                session: session(),
                change,
            },
            "type",
            "change_goal",
        );
    }
    round_trip(
        &Response::BackgroundOutput(BackgroundOutput {
            text: "Tests passed.\n".to_owned(),
            total_bytes: 9000,
            truncated: true,
        }),
        "type",
        "background_output",
    );
}

#[test]
fn phase_23_statuses_round_trip_and_older_activity_defaults() {
    use ensemblr_core::failure::{DetailSource, FailureDetail};
    use ensemblr_protocol::LiveStatus;

    for (status, tag) in [
        (
            LiveStatus::Retrying {
                attempt: Some(2),
                max_attempts: Some(4),
                next_at: Some(1000),
                detail: FailureDetail::new(DetailSource::Provider, "Busy", Some(503)),
            },
            "retrying",
        ),
        (LiveStatus::Compacting, "compacting"),
        (LiveStatus::Unresponsive { since: 1000 }, "unresponsive"),
    ] {
        round_trip(&status, "status", tag);
        let view = SessionActivity {
            status: Some(status),
            ..activity()
        };
        assert_eq!(
            serde_json::from_value::<SessionActivity>(serde_json::to_value(&view).unwrap())
                .unwrap(),
            view
        );
    }

    let old = serde_json::to_value(activity()).unwrap();
    assert!(old.get("status").is_none());
    assert!(
        serde_json::from_value::<SessionActivity>(old)
            .unwrap()
            .status
            .is_none()
    );
}
