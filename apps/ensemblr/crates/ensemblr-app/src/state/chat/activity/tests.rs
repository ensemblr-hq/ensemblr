use std::time::Duration;

use ensemblr_client::{
    ActivityBrief, Client, Failure, GoalCapability, GoalStatus, SessionActivity, SessionChange,
};
use gpui::{Entity, TestAppContext};
use serde_json::json;

use super::super::timeline::{
    SessionTimeline, TimelineFeed,
    tests::{feed, timeline, view},
};
use super::{ActivityPopover, OUTPUT_INTERVAL, StopRequest};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::activity::{output_reply, short_output, stale, tasks};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};

/// A full feed view supplies activity and marks, and deltas replace the live view.
#[gpui::test]
fn folds_view_marks_and_stale_activity(cx: &mut TestAppContext) {
    let timeline = timeline(cx);
    let TimelineFeed::View(mut initial) = view(Vec::new(), Vec::new(), false) else {
        unreachable!();
    };
    initial.summary.activity = ActivityBrief {
        background: 1,
        goal: Some(GoalStatus::Active),
        stale: false,
    };
    initial.detail.activity = tasks(1);
    feed(&timeline, TimelineFeed::View(initial), cx);
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.activity().background.len(), 1);
        assert_eq!(timeline.activity_brief().goal, Some(GoalStatus::Active));
    });

    feed(
        &timeline,
        TimelineFeed::Changes(vec![SessionChange::Activity(stale())]),
        cx,
    );
    timeline.read_with(cx, |timeline, _| {
        assert!(timeline.activity().stale);
        assert_eq!(timeline.activity().background.len(), 3);
        assert_eq!(timeline.activity_brief().background, 1);
    });
}

/// Attaches the fake daemon's client to a timeline driven by hand.
fn connected_timeline(
    fake: &FakeDaemon,
    runtime: &tokio::runtime::Runtime,
    cx: &mut TestAppContext,
) -> Entity<SessionTimeline> {
    FakeDaemon::allow(cx);
    let client = runtime
        .block_on(Client::connect(fake.socket(), "activity tests"))
        .unwrap();
    let timeline = timeline(cx);
    timeline.update(cx, |timeline, _| {
        timeline.client = Some(client);
        timeline.io = Some(Io::new(runtime.handle().clone()));
    });
    activity(&timeline, tasks(1), cx);
    timeline
}

/// Delivers a live activity snapshot to the timeline.
fn activity(
    timeline: &Entity<SessionTimeline>,
    activity: SessionActivity,
    cx: &mut TestAppContext,
) {
    feed(
        timeline,
        TimelineFeed::Changes(vec![SessionChange::Activity(activity)]),
        cx,
    );
}

/// Releases the poll's cooldown before the next request can start.
fn next_second(cx: &mut TestAppContext) {
    cx.run_until_parked();
    cx.executor()
        .advance_clock(OUTPUT_INTERVAL + Duration::from_millis(1));
    cx.run_until_parked();
}

/// Only the visible tail is polled and a task ending gets one final read.
#[gpui::test]
fn output_poll_runs_only_while_shown_with_one_final_read(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| output_reply(&short_output()));
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    timeline.update(cx, |timeline, cx| {
        timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
        timeline.select_background("task-0", cx);
    });
    next_second(cx);
    assert_eq!(fake.requests("read_background_output").len(), 0);
    timeline.update(cx, |timeline, cx| timeline.show_background_output(true, cx));
    wait_until(cx, |cx| {
        timeline.read_with(cx, |timeline, _| timeline.activity_ui().output.is_some())
    });
    assert_eq!(fake.requests("read_background_output").len(), 1);
    activity(&timeline, tasks(0), cx);
    next_second(cx);
    wait_until(cx, |_| fake.requests("read_background_output").len() == 2);
    wait_until(cx, |cx| {
        timeline.read_with(cx, |timeline, _| !timeline.activity_ui().output_pending)
    });
    next_second(cx);
    assert_eq!(fake.requests("read_background_output").len(), 2);
    timeline.update(cx, |timeline, cx| timeline.set_activity_popover(None, cx));
    next_second(cx);
    assert_eq!(fake.requests("read_background_output").len(), 2);
    assert!(timeline.read_with(cx, |timeline, _| timeline.activity_ui().output.is_none()));
}

/// Closing a running task's tail prevents subsequent polls.
#[gpui::test]
fn closing_the_popover_stops_reads_for_a_running_task(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| output_reply(&short_output()));
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    timeline.update(cx, |timeline, cx| {
        timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
        timeline.select_background("task-0", cx);
        timeline.show_background_output(true, cx);
    });
    wait_until(cx, |cx| {
        timeline.read_with(cx, |timeline, _| timeline.activity_ui().output.is_some())
    });
    timeline.update(cx, |timeline, cx| timeline.set_activity_popover(None, cx));
    next_second(cx);
    assert_eq!(fake.requests("read_background_output").len(), 1);
}

/// Keeps the last tail while stale and resumes reads when activity is confirmed again.
#[gpui::test]
fn a_stale_session_pauses_reads_and_stop_requests(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| output_reply(&short_output()));
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    timeline.update(cx, |timeline, cx| {
        timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
        timeline.select_background("task-0", cx);
        timeline.show_background_output(true, cx);
    });
    wait_until(cx, |cx| {
        timeline.read_with(cx, |timeline, _| timeline.activity_ui().output.is_some())
    });
    activity(&timeline, stale(), cx);
    timeline.update(cx, |timeline, cx| {
        timeline.stop_background("task-0", "run-0", cx);
    });
    next_second(cx);
    assert_eq!(fake.requests("stop_background").len(), 0);
    assert_eq!(fake.requests("read_background_output").len(), 1);
    assert!(timeline.read_with(cx, |timeline, _| timeline.activity_ui().output.is_some()));

    activity(&timeline, tasks(1), cx);
    wait_until(cx, |_| fake.requests("read_background_output").len() == 2);
}

/// A stop is pending until the next snapshot drops the task, and gone tasks send nothing.
#[gpui::test]
fn pending_stop_settles_when_the_task_ends(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| done());
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    timeline.update(cx, |timeline, cx| {
        timeline.stop_background("task-0", "run-0", cx);
        timeline.stop_background("task-0", "run-0", cx);
        assert_eq!(
            timeline.activity_ui().stops.get("task-0"),
            Some(&StopRequest::Pending)
        );
    });
    wait_until(cx, |_| fake.requests("stop_background").len() == 1);
    activity(&timeline, tasks(0), cx);
    timeline.update(cx, |timeline, cx| {
        timeline.stop_background("task-0", "run-0", cx);
        assert!(timeline.activity_ui().stops.is_empty());
    });
    next_second(cx);
    assert_eq!(fake.requests("stop_background").len(), 1);
}

/// Keeps a stop failure visible through ordinary progress updates for that task.
#[gpui::test]
fn a_refused_stop_survives_unrelated_progress(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| json!({"err": {"code": "refused"}}));
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    timeline.update(cx, |timeline, cx| {
        timeline.stop_background("task-0", "run-0", cx);
    });
    let refused = |cx: &mut TestAppContext| {
        timeline.read_with(cx, |timeline, _| {
            timeline.activity_ui().stops.get("task-0")
                == Some(&StopRequest::Failed(Failure::Refused))
        })
    };
    wait_until(cx, refused);

    let mut progress = tasks(1);
    progress.background[0].task.summary = Some("Still running".to_owned());
    activity(&timeline, progress, cx);
    assert!(refused(cx));
    activity(&timeline, tasks(0), cx);
    assert!(timeline.read_with(cx, |timeline, _| timeline.activity_ui().stops.is_empty()));
}

/// Sends Clear on a slash-command Harness that has reported no goal state.
#[gpui::test]
fn slash_goal_can_clear_without_a_confirmed_goal(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| done());
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    let mut slash = SessionActivity::default();
    slash.capabilities.goal = GoalCapability::SlashCommand;
    activity(&timeline, slash, cx);
    timeline.update(cx, |timeline, cx| {
        assert!(timeline.activity().goal.is_none());
        timeline.set_activity_popover(Some(ActivityPopover::GoalEditor), cx);
        assert_eq!(
            timeline.activity_ui().popover,
            Some(ActivityPopover::GoalEditor)
        );
        timeline.change_goal(ensemblr_client::GoalChange::Clear, cx);
        assert!(timeline.activity_ui().goal_pending);
    });
    wait_until(cx, |cx| {
        timeline.read_with(cx, |timeline, _| !timeline.activity_ui().goal_pending)
    });
    let requests = fake.requests("change_goal");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["change"], json!({"type": "clear"}));
}

/// A goal change the model declines reports it didn't start, so the editor
/// never waits for an answer that can't come.
#[gpui::test]
fn a_goal_change_reports_whether_it_started(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| done());
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    let set = || ensemblr_client::GoalChange::Set {
        objective: "Ship it".to_owned(),
        token_budget: None,
    };
    let mut native = SessionActivity::default();
    native.capabilities.goal = GoalCapability::Native;
    activity(&timeline, native.clone(), cx);
    assert!(timeline.update(cx, |timeline, cx| timeline.change_goal(set(), cx)));
    assert!(
        !timeline.update(cx, |timeline, cx| timeline.change_goal(set(), cx)),
        "one is already on its way"
    );
    wait_until(cx, |cx| {
        timeline.read_with(cx, |timeline, _| !timeline.activity_ui().goal_pending)
    });

    native.stale = true;
    activity(&timeline, native, cx);
    assert!(
        !timeline.update(cx, |timeline, cx| timeline.change_goal(set(), cx)),
        "contact is lost"
    );
    activity(&timeline, SessionActivity::default(), cx);
    assert!(
        !timeline.update(cx, |timeline, cx| timeline.change_goal(set(), cx)),
        "the Harness has no goal to set"
    );
}

/// The palette hides goal commands absent from the focused Session's capabilities.
#[gpui::test]
fn capability_deltas_hide_and_reveal_goal_commands(cx: &mut TestAppContext) {
    use crate::command::activity::Facts;
    use crate::command::tests::contexts;
    use crate::model::palette::{Scorer, match_commands};
    use crate::state::fake_daemon::activity::goal;

    let timeline = timeline(cx);
    let (_, mut ctx) = contexts()
        .into_iter()
        .find(|(name, _)| *name == "workspace selected")
        .unwrap();
    let mut slash = SessionActivity::default();
    slash.capabilities.goal = GoalCapability::SlashCommand;
    for (snapshot, expected) in [
        (SessionActivity::default(), [false; 5]),
        (tasks(1), [true, true, false, false, false]),
        (goal(GoalStatus::Active), [false, true, true, true, false]),
        (goal(GoalStatus::Paused), [false, true, true, false, true]),
        (slash, [false, true, true, false, false]),
        (stale(), [true, false, false, false, false]),
    ] {
        activity(&timeline, snapshot, cx);
        ctx.activity = timeline.read_with(cx, |timeline, _| Facts::of(timeline));
        let mut scorer = Scorer::default();
        let rows = match_commands("", &ctx, &mut scorer);
        for (label, visible) in [
            "Show Background Work",
            "Set Goal",
            "Clear Goal",
            "Pause Goal",
            "Resume Goal",
        ]
        .into_iter()
        .zip(expected)
        {
            assert_eq!(
                rows.iter().any(|(_, row)| row.label == label),
                visible,
                "{label}",
            );
        }
    }
}

/// A replaced run loses its selection and an old click sends no request.
#[gpui::test]
fn stale_background_controls_do_not_target_the_replacement(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| output_reply(&short_output()));
    let runtime = runtime::start().unwrap();
    let timeline = connected_timeline(&fake, &runtime, cx);
    timeline.update(cx, |timeline, cx| {
        timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
        timeline.select_background_run("task-0", "run-0", cx);
        timeline.show_background_output(true, cx);
    });
    wait_until(cx, |_| fake.requests("read_background_output").len() == 1);
    let mut replacement = tasks(1);
    replacement.background[0].run = "new-run".to_owned();
    activity(&timeline, replacement, cx);

    timeline.update(cx, |timeline, cx| {
        timeline.select_background_run("task-0", "run-0", cx);
        timeline.show_background_output(true, cx);
        timeline.stop_background("task-0", "run-0", cx);
        let state = timeline.activity_ui();
        assert_eq!(state.selected, None);
        assert!(state.output.is_none());
    });
    next_second(cx);
    assert_eq!(fake.requests("read_background_output").len(), 1);
    assert_eq!(
        fake.requests("stop_background"),
        [] as [serde_json::Value; 0]
    );
}
