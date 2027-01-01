use std::time::Duration;

use ensemblr_core::HarnessId;
use ensemblr_harness::{
    AssistantMessage, Background, BackgroundEnded, BackgroundOutcome, BackgroundStarted,
    BackgroundStatus, ContentBlock, Event, Message, TaskUsage,
};
use ensemblr_protocol::{BackgroundTaskView, GoalCapability, SessionCapabilities, StopProblem};
use serde_json::Map;
use tokio::time::Instant;

use super::{Activity, Update};
/// A running shell fixture identified by `id`.
fn started(id: &str) -> Background {
    Background::Started(BackgroundStarted {
        id: id.to_owned(),
        run_id: None,
        call: None,
        kind: "shell".into(),
        is_backgrounded: None,
        description: "Compile".into(),
        extra: Map::new(),
    })
}

/// A shell `id` finished with `outcome`.
fn ended(id: &str, outcome: BackgroundOutcome) -> Background {
    Background::Ended(BackgroundEnded {
        id: id.to_owned(),
        run_id: None,
        call: None,
        outcome,
        summary: String::new(),
        exit_code: None,
        duration_ms: None,
        output: None,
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
            run_id: None,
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
        now,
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

/// A membership update retains earlier progress, timing, and paused status.
#[test]
fn snapshot_keeps_live_metadata_for_surviving_tasks() {
    let mut activity = Activity::new(HarnessId::ClaudeCode, SessionCapabilities::default());
    let now = Instant::now();
    activity.observe(&Event::Background(started("test")), now);
    let mut snapshot = activity.view.background[0].task.clone();
    let started_at = snapshot.started_at.take();
    let usage = TaskUsage {
        tokens: 25,
        tool_uses: 2,
        duration_ms: 10,
    };
    activity.observe(
        &Event::Background(Background::Progress {
            id: "test".into(),
            run_id: None,
            usage: Some(usage),
            last_tool: Some("Read".into()),
            summary: Some("Reading".into()),
        }),
        now,
    );
    activity.observe(
        &Event::Background(Background::Updated {
            id: "test".into(),
            run_id: None,
            status: Some(BackgroundStatus::Paused),
            is_backgrounded: None,
            error: None,
        }),
        now,
    );
    activity.observe(
        &Event::Background(Background::Snapshot(vec![snapshot])),
        now,
    );

    let task = &activity.view.background[0].task;
    assert_eq!(task.started_at, started_at);
    assert_eq!(task.usage, Some(usage));
    assert_eq!(task.last_tool.as_deref(), Some("Read"));
    assert_eq!(task.summary.as_deref(), Some("Reading"));
    assert_eq!(task.status, BackgroundStatus::Paused);
}

/// A foreground shell only becomes live background work on a move or snapshot.
#[test]
fn foreground_start_waits_for_background_membership() {
    let caps = SessionCapabilities {
        stop_background: true,
        ..SessionCapabilities::default()
    };
    let now = Instant::now();
    let Background::Started(mut foreground) = started("test") else {
        unreachable!()
    };
    foreground.is_backgrounded = Some(false);
    for use_snapshot in [false, true] {
        let mut activity = Activity::new(HarnessId::ClaudeCode, caps);
        activity.observe(
            &Event::Background(Background::Started(foreground.clone())),
            now,
        );
        assert!(!activity.keeps_awake());
        assert_eq!(activity.begin_stop("test"), Ok(None));

        let event = if use_snapshot {
            Background::Snapshot(vec![super::started(
                &foreground,
                HarnessId::ClaudeCode,
                caps,
            )])
        } else {
            Background::Updated {
                id: "test".into(),
                run_id: None,
                status: None,
                is_backgrounded: Some(true),
                error: None,
            }
        };
        activity.observe(&Event::Background(event), now);
        assert!(activity.keeps_awake());
        assert_eq!(
            activity.begin_stop("test"),
            Ok(Some(BackgroundStatus::Running))
        );
    }
}

/// A late shell result after snapshot removal retains the shell kind in history.
#[test]
fn a_late_end_after_snapshot_removal_keeps_its_shell_kind() {
    use crate::sessions::normalize::{Change, background_end};
    use ensemblr_core::timeline::{BackgroundPhase, EntryKind, KeptRun};
    use ensemblr_harness::BackgroundKind;

    let mut activity = Activity::new(HarnessId::ClaudeCode, SessionCapabilities::default());
    let now = Instant::now();
    activity.observe(&Event::Background(started("test")), now);
    activity.observe(&Event::Background(Background::Snapshot(vec![])), now);
    assert_eq!(activity.view.background, Vec::<BackgroundTaskView>::new());
    let Background::Ended(end) = ended("test", BackgroundOutcome::Completed) else {
        unreachable!()
    };
    assert!(matches!(
        background_end(
            end.clone(),
            activity.ending_task(&end),
            false,
            KeptRun::default(),
            &ensemblr_core::terminal::Redactor::default(),
        ),
        Change::Entry {
            kind: EntryKind::Background {
                kind: BackgroundKind::Shell,
                phase: BackgroundPhase::Ended {
                    outcome: BackgroundOutcome::Completed,
                    ..
                },
                ..
            },
            ..
        }
    ));
    activity.observe(&Event::Background(Background::Ended(end.clone())), now);
    assert_eq!(activity.ending_task(&end), None);
}

/// A timed-out stop leaves a retryable row with an unknown outcome after ten seconds.
#[test]
fn stop_timeout_allows_deliberate_retry_without_a_snapshot() {
    let caps = SessionCapabilities {
        stop_background: true,
        ..SessionCapabilities::default()
    };
    let mut activity = Activity::new(HarnessId::ClaudeCode, caps);
    let now = Instant::now();
    activity.observe(&Event::Background(started("test")), now);
    let previous = activity.begin_stop("test").unwrap().unwrap();
    activity.stop_failed("test", StopProblem::OutcomeUnknown, previous, now);
    activity.settle_stops(now + Duration::from_secs(9));
    assert_eq!(activity.begin_stop("test"), Ok(None));
    activity.settle_stops(now + Duration::from_secs(10));
    assert_eq!(
        activity.view.background[0].stop_problem,
        Some(StopProblem::OutcomeUnknown)
    );
    assert_eq!(activity.stop_deadline(), None);
    assert_eq!(
        activity.begin_stop("test"),
        Ok(Some(BackgroundStatus::Running))
    );
}

/// Starts expose output for a shell or Monitor and hide it for other work.
#[test]
fn output_is_available_only_for_shells_and_monitors() {
    let caps = SessionCapabilities {
        read_output: true,
        ..SessionCapabilities::default()
    };
    let mut activity = Activity::new(HarnessId::ClaudeCode, caps);
    let Background::Started(start) = started("test") else {
        unreachable!()
    };
    for (kind, has_output) in [
        ("local_bash", true),
        ("monitor_ws", true),
        ("local_agent", false),
    ] {
        activity.observe(
            &Event::Background(Background::Started(BackgroundStarted {
                id: kind.into(),
                run_id: None,
                kind: kind.into(),
                ..start.clone()
            })),
            Instant::now(),
        );
        assert_eq!(
            activity.view.background.last().unwrap().task.has_output,
            has_output
        );
    }
}

/// A newer run's progress invalidates an old row even before the next snapshot.
#[test]
fn replacement_progress_invalidates_the_previous_run() {
    let mut activity = Activity::new(HarnessId::ClaudeCode, SessionCapabilities::default());
    let Background::Started(mut start) = started("test") else {
        unreachable!()
    };
    start.run_id = Some("1".to_owned());
    let now = Instant::now();
    activity.observe(&Event::Background(Background::Started(start)), now);
    let token = activity.view.background[0].run.clone();
    assert!(activity.live_run("test", &token).is_some());
    let progress = Event::Background(Background::Progress {
        id: "test".to_owned(),
        run_id: Some("2".to_owned()),
        usage: None,
        last_tool: None,
        summary: None,
    });
    assert_eq!(activity.observe(&progress, now), Update::Immediate);
    assert!(activity.live_run("test", &token).is_none());
    assert!(activity.readable_run("test", &token).is_none());
}

/// A call named `id` that runs `command`.
pub(super) fn call(id: &str, command: &str) -> Event {
    Event::Assistant(AssistantMessage {
        message: Message {
            id: format!("message-{id}"),
            model: "fake".to_owned(),
            content: vec![ContentBlock::ToolUse {
                id: id.to_owned(),
                name: "Bash".to_owned(),
                input: serde_json::json!({ "command": command }),
                extra: Map::new(),
            }],
            stop_reason: None,
            extra: Map::new(),
        },
        parent_tool_use_id: None,
        session_id: String::new(),
        error: None,
        extra: Map::new(),
    })
}

/// A finished run stops owning its task's output once another run takes the
/// id, also when the Harness names no runs.
#[test]
fn a_finished_run_gives_up_its_output_to_the_next_one() {
    let mut activity = Activity::new(HarnessId::ClaudeCode, SessionCapabilities::default());
    let now = Instant::now();
    activity.observe(&Event::Background(started("test")), now);
    let first = activity.view.background[0].run.clone();
    let end = ended("test", BackgroundOutcome::Completed);
    activity.observe(&Event::Background(end), now);
    assert!(activity.readable_run("test", &first).is_some());

    activity.observe(&Event::Background(started("test")), now);

    let second = activity.view.background[0].run.clone();
    assert_ne!(first, second);
    assert!(activity.readable_run("test", &first).is_none());
    assert!(activity.readable_run("test", &second).is_some());

    let end = ended("test", BackgroundOutcome::Completed);
    activity.observe(&Event::Background(end), now);
    let Background::Started(start) = started("test") else {
        unreachable!()
    };
    let foreground = BackgroundStarted {
        is_backgrounded: Some(false),
        ..start
    };
    activity.observe(&Event::Background(Background::Started(foreground)), now);
    assert!(activity.readable_run("test", &second).is_none());
}

/// A running task's command is the one its launching call ran, however many
/// calls came after it. A task nothing named a command for has none.
#[test]
fn a_task_keeps_the_command_of_the_call_that_launched_it() {
    let mut activity = Activity::new(HarnessId::ClaudeCode, SessionCapabilities::default());
    let now = Instant::now();
    activity.observe(&call("launch", "just serve"), now);
    let Background::Started(start) = started("test") else {
        unreachable!()
    };
    activity.observe(
        &Event::Background(Background::Started(BackgroundStarted {
            call: Some("launch".to_owned()),
            ..start
        })),
        now,
    );
    for n in 0..super::RECENT_TASKS * 2 {
        activity.observe(&call(&format!("later-{n}"), "true"), now);
    }

    assert_eq!(activity.commands.len(), super::RECENT_TASKS);
    let redactor = ensemblr_core::terminal::Redactor::default();
    let task = activity.view.background[0].task.clone();
    assert_eq!(
        activity.command_of(&task, &redactor).as_deref(),
        Some("just serve")
    );
    let unknown = ensemblr_harness::BackgroundTask {
        call: Some("later-0".to_owned()),
        ..task
    };
    assert_eq!(activity.command_of(&unknown, &redactor), None);
}
