use std::time::Duration;

use ensemblr_core::HarnessId;
use ensemblr_harness::{
    Background, BackgroundEnded, BackgroundOutcome, BackgroundStarted, BackgroundStatus, Event,
    TaskUsage,
};
use ensemblr_protocol::{BackgroundTaskView, GoalCapability, SessionCapabilities, StopProblem};
use serde_json::Map;
use tokio::time::Instant;

use super::{Activity, Update};
/// A running shell fixture identified by `id`.
fn started(id: &str) -> Background {
    Background::Started(BackgroundStarted {
        id: id.to_owned(),
        call: String::new(),
        kind: "shell".into(),
        description: "Compile".into(),
        extra: Map::new(),
    })
}

/// A shell `id` finished with `outcome`.
fn ended(id: &str, outcome: BackgroundOutcome) -> Background {
    Background::Ended(BackgroundEnded {
        id: id.to_owned(),
        call: String::new(),
        outcome,
        summary: String::new(),
        extra: Map::new(),
    })
}

/// Progress retains earlier fields, publishes the latest value at one deadline
/// and leaves the next interval unarmed until another update arrives.
#[test]
fn progress_folds_into_one_publication_per_second() {
    let mut activity = Activity::new(HarnessId::Fake, SessionCapabilities::default());
    let now = Instant::now();
    assert_eq!(
        activity.observe(&Event::Background(started("test")), now),
        Update::Immediate
    );
    let progress = |tokens, summary| {
        Event::Background(Background::Progress {
            id: "test".into(),
            usage: Some(TaskUsage {
                tokens,
                tool_uses: 1,
                duration_ms: 10,
            }),
            last_tool: None,
            summary,
        })
    };
    activity.observe(&progress(1, Some("Compiling".into())), now);
    activity.observe(&progress(2, None), now + Duration::from_millis(200));

    assert_eq!(activity.deadline, Some(now + Duration::from_secs(1)));
    let task = &activity.view.background[0].task;
    assert_eq!(task.usage.unwrap().tokens, 2);
    assert_eq!(task.summary.as_deref(), Some("Compiling"));
}

/// A second stop cannot race a pending stop, a timeout awaits the snapshot,
/// and an end after the timeout removes the task with its real outcome.
#[test]
fn stop_timeout_waits_for_the_next_snapshot_or_end() {
    let mut activity = Activity::new(HarnessId::Fake, SessionCapabilities::default());
    let now = Instant::now();
    activity.view.capabilities.stop_background = true;
    activity.observe(&Event::Background(started("test")), now);
    let snapshot = activity.view.background[0].task.clone();
    assert!(activity.begin_stop("test").unwrap().is_some());
    assert!(activity.begin_stop("test").unwrap().is_none());
    activity.stop_failed(
        "test",
        StopProblem::OutcomeUnknown,
        BackgroundStatus::Running,
    );
    assert!(activity.begin_stop("test").unwrap().is_none());
    activity.observe(
        &Event::Background(Background::Snapshot(vec![snapshot])),
        now,
    );
    assert!(activity.begin_stop("test").unwrap().is_some());
    activity.observe(
        &Event::Background(ended("test", BackgroundOutcome::Completed)),
        now,
    );

    assert!(activity.begin_stop("test").unwrap().is_none());
    assert_eq!(activity.view.background, Vec::<BackgroundTaskView>::new());
    assert_eq!(activity.view.capabilities.goal, GoalCapability::None);
}

/// A retained task is still stopping after an acknowledged request. A
/// replacement snapshot that omits it makes a new stop a no-op.
#[test]
fn acknowledged_stop_waits_for_disappearance() {
    let caps = SessionCapabilities {
        stop_background: true,
        ..SessionCapabilities::default()
    };
    let mut activity = Activity::new(HarnessId::ClaudeCode, caps);
    let now = Instant::now();
    activity.observe(&Event::Background(started("test")), now);
    let task = activity.view.background[0].task.clone();
    assert_eq!(
        activity.begin_stop("test"),
        Ok(Some(BackgroundStatus::Running))
    );
    activity.observe(&Event::Background(Background::Snapshot(vec![task])), now);
    assert_eq!(activity.begin_stop("test"), Ok(None));
    activity.observe(&Event::Background(Background::Snapshot(Vec::new())), now);
    assert_eq!(activity.begin_stop("test"), Ok(None));
    assert_eq!(activity.view.background, Vec::<BackgroundTaskView>::new());
}

/// Null goal confirms a sent clear, and otherwise marks a known goal reached.
#[test]
fn claude_goal_notice_depends_on_clear_already_being_sent() {
    use ensemblr_core::timeline::SessionNotice;
    use ensemblr_harness::{Goal, GoalStatus};

    let caps = SessionCapabilities {
        goal: GoalCapability::SlashCommand,
        ..SessionCapabilities::default()
    };
    let mut activity = Activity::new(HarnessId::ClaudeCode, caps);
    let goal = Goal {
        objective: "Finish the release".into(),
        status: GoalStatus::Active,
        iterations: None,
        last_reason: None,
        tokens_used: None,
        token_budget: None,
        elapsed_secs: None,
    };
    assert!(matches!(
        activity.goal(Some(goal.clone())),
        Some(SessionNotice::GoalSet { .. })
    ));
    assert_eq!(activity.goal(None), Some(SessionNotice::GoalReached));
    activity.goal(Some(goal));
    activity.clear_sent = true;
    assert_eq!(activity.goal(None), Some(SessionNotice::GoalCleared));
    assert_eq!(activity.goal(None), None);
}
