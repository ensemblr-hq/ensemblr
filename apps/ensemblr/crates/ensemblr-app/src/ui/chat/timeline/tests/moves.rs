//! The user's move of a running command to the background, and the time the
//! working row shows while one runs (ADR 0329).

use ensemblr_client::{SessionActivity, SessionChange, SessionState, SessionSummary};
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_core::{HarnessId, WorkspaceId};
use ensemblr_ui::timeline::Entry;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, Window};
use gpui_component::WindowExt as _;
use serde_json::json;
use std::time::Duration;

use super::super::row;
use super::{TimelineView, draw, open_view};
use crate::runtime;
use crate::state::chat::timeline::tests::{connected, feed, prompt, session, text, view};
use crate::state::chat::timeline::{SessionTimeline, TimelineFeed};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};

/// The selector of the button on the call at sequence 2.
const BUTTON: &str = "to-background-2";

/// A shell call `call` at `seq`, made at `at`, in the turn that runs.
fn shell(seq: u64, call: &str, at: i64) -> TimelineEntry {
    TimelineEntry {
        at,
        kind: EntryKind::ToolCall {
            call: call.to_owned(),
            tool: "Bash".to_owned(),
            input: json!({"command": "ffmpeg -i in.mov out.mp4"}),
        },
        ..text(seq, "")
    }
}

/// Delivers the calls that hold the turn to `timeline`.
fn holds(timeline: &Entity<SessionTimeline>, calls: &[&str], cx: &mut TestAppContext) {
    let activity = SessionActivity {
        foreground_calls: calls.iter().map(|call| (*call).to_owned()).collect(),
        ..SessionActivity::default()
    };
    let change = SessionChange::Activity(activity);
    feed(timeline, TimelineFeed::Changes(vec![change]), cx);
}

/// A window on a Session of `fake` whose turn runs `entries`.
fn running(
    fake: &FakeDaemon,
    runtime: &tokio::runtime::Runtime,
    entries: Vec<TimelineEntry>,
    cx: &mut TestAppContext,
) -> (
    Entity<SessionTimeline>,
    VisualTestContext,
    Entity<TimelineView>,
) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let timeline = connected(fake, runtime, "moves", cx);
    feed(&timeline, view(entries, Vec::new(), false), cx);
    let summary = SessionSummary::new(
        session(),
        WorkspaceId::from_uuid(uuid::Uuid::from_u128(0x8b)),
        HarnessId::ClaudeCode,
        None,
        SessionState::Running,
    );
    let change = SessionChange::Summary { summary };
    feed(&timeline, TimelineFeed::Changes(vec![change]), cx);
    let (window, shown) = open_view(timeline.clone(), None, cx);
    (timeline, window, shown)
}

/// Draws the window after what came in.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    draw(cx);
}

#[gpui::test]
fn the_button_moves_the_command_that_holds_the_turn(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| done());
    let runtime = runtime::start().unwrap();
    let entries = vec![prompt(1, "render it"), shell(2, "toolu_render", 2_000)];
    let (timeline, mut cx, _view) = running(&fake, &runtime, entries, cx);
    redraw(&mut cx);
    assert!(
        cx.debug_bounds(BUTTON).is_none(),
        "no button before the Harness says the command holds the turn"
    );

    holds(&timeline, &["toolu_render"], &mut cx);
    redraw(&mut cx);
    let button = cx.debug_bounds(BUTTON).unwrap();
    cx.simulate_click(button.center(), Modifiers::default());
    wait_until(&mut cx, |_| fake.requests("move_to_background").len() == 1);
    assert_eq!(
        fake.requests("move_to_background")[0]["call"],
        "toolu_render"
    );
    wait_until(&mut cx, |cx| {
        timeline.read_with(cx, |timeline, _| timeline.activity_ui().moves.is_empty())
    });

    holds(&timeline, &[], &mut cx);
    redraw(&mut cx);
    assert!(cx.debug_bounds(BUTTON).is_none());
    let opened = timeline.read_with(&cx, |timeline, _| timeline.toggled().len());
    assert_eq!(opened, 0, "the press doesn't open the line");
}

#[gpui::test]
fn the_keyboard_reaches_the_button_and_a_refusal_shows_a_message(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| json!({"err": {"code": "refused"}}));
    let runtime = runtime::start().unwrap();
    let entries = vec![prompt(1, "render it"), shell(2, "toolu_render", 2_000)];
    let (timeline, mut cx, _view) = running(&fake, &runtime, entries, cx);
    holds(&timeline, &["toolu_render"], &mut cx);
    redraw(&mut cx);

    cx.update(Window::blur);
    for _ in 0..12 {
        if !fake.requests("move_to_background").is_empty() {
            break;
        }
        cx.update(Window::focus_next);
        redraw(&mut cx);
        ensemblr_ui::test_support::press("enter", &mut cx);
        redraw(&mut cx);
    }

    wait_until(&mut cx, |_| !fake.requests("move_to_background").is_empty());
    wait_until(&mut cx, |cx| {
        timeline.read_with(cx, |timeline, _| timeline.activity_ui().moves.is_empty())
    });
    redraw(&mut cx);
    let messages = cx.update(|window, cx| window.notifications(cx).len());
    assert_eq!(messages, 1);
    assert!(cx.debug_bounds(BUTTON).is_some(), "the user can try again");
}

#[gpui::test]
fn the_working_row_counts_from_the_newest_call_that_runs(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| done());
    let runtime = runtime::start().unwrap();
    let now = i64::try_from(cx.update(|cx| ensemblr_ui::clock::now_ms(cx))).unwrap();
    let entries = vec![
        prompt(1, "render it"),
        shell(2, "toolu_first", now - 500_000),
        shell(3, "toolu_render", now - 410_000),
    ];
    let (timeline, cx, view) = running(&fake, &runtime, entries, cx);
    let elapsed = cx.read(|cx| {
        let built = view.read(cx).built.clone();
        row::live(&built, &timeline, cx)
            .into_iter()
            .find_map(|line| match line.entry {
                Entry::Working(working) => working.elapsed,
                _ => None,
            })
            .unwrap()
    });
    assert!(
        (Duration::from_secs(410)..Duration::from_secs(500)).contains(&elapsed),
        "{elapsed:?}"
    );
}
