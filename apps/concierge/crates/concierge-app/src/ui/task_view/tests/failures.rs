//! A failed turn's row and a failed agent's opened card (ADR 0328): the
//! sentence, the raw error behind Details, and the ways on, by pointer and by
//! keyboard.

use concierge_client::{Author, Entry, EntryCause, EntryKind, TaskStatus};
use concierge_core::{FailureCause, Harness, TurnFailure};
use ensemblr_ui::focus::RING;
use ensemblr_ui::probe::bounds;
use ensemblr_ui::test_support::press;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, Window, px, size};
use serde_json::json;

use super::sending::connect;
use super::{attach, draw, entry, said, shown, task_view};
use crate::model::rows::Row;
use crate::model::selection::{Selection, SettingsSection};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::ui::task_view::TaskView;

/// What Codex says of a login that ran out.
const EXPIRED: &str = "Your access token could not be refreshed: invalid_grant";

/// Why something failed, as `failure` with `said`, on this Machine.
fn cause(failure: TurnFailure, said: &str) -> EntryCause {
    EntryCause {
        cause: FailureCause::said(failure, said),
        here: true,
    }
}

/// The history of a turn whose agent on Codex, started by the call `a1`, lost
/// its sign-in.
fn failed_agent() -> Vec<Entry> {
    vec![
        said(1, Author::User, "Check March", None),
        entry(
            2,
            EntryKind::ToolCall {
                call: "a1".to_owned(),
                tool: "mcp__concierge-agents__start_agent".to_owned(),
                input: r#"{"description": "Check the totals", "prompt": "Add up"}"#.to_owned(),
            },
        ),
        entry(
            3,
            EntryKind::AgentStarted {
                call: "a1".to_owned(),
                harness: Harness::Codex,
                model: None,
                description: "Check the totals".to_owned(),
            },
        ),
        entry(
            4,
            EntryKind::ToolResult {
                call: "a1".to_owned(),
                output: EXPIRED.to_owned(),
                failed: true,
                refused: false,
                cause: Some(cause(TurnFailure::NotSignedIn, EXPIRED)),
            },
        ),
    ]
}

/// The history of a turn that ended in `failure`, of which Claude said `said`.
fn failed_turn(failure: TurnFailure, words: &str) -> Vec<Entry> {
    vec![
        said(1, Author::User, "Check March", None),
        entry(
            2,
            EntryKind::Notice {
                text: format!("The turn failed: {words}"),
                remedy: None,
                cause: Some(cause(failure, words)),
            },
        ),
    ]
}

/// Whether the raw error of a failure shows in `view`.
fn details_open(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> bool {
    use crate::model::rows::Fold;
    view.read_with(cx, |view, _| {
        view.history.is_open(&Fold::Details("a1".into())) || view.history.is_open(&Fold::Message(1))
    })
}

/// Presses Tab until the keyboard's ring is on the element `selector`.
fn tab_to(selector: &'static str, cx: &mut VisualTestContext) {
    cx.update(Window::focus_next);
    for _ in 0..40 {
        press("tab", cx);
        draw(cx);
        let on = cx.debug_bounds(RING).zip(cx.debug_bounds(selector));
        if on.is_some_and(|(ring, at)| at.contains(&ring.center())) {
            return;
        }
    }
    panic!("Tab never reached {selector}");
}

#[gpui::test]
fn the_keyboard_opens_a_failed_agent_and_its_raw_error_and_signs_in(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("fix_harness") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (view, model, cx, kept) = task_view(cx);
    connect(&model, &fake, &kept, cx);
    attach(&model, failed_agent(), TaskStatus::Idle, cx);
    draw(cx);

    tab_to("subagent-1", cx);
    press("enter", cx);
    draw(cx);
    let rows = shown(&view, cx);
    assert!(
        matches!(rows[1], Row::Subagent { open: true, .. }),
        "{rows:?}"
    );
    assert!(cx.debug_bounds("failure-1").is_some());
    assert!(!details_open(&view, cx));

    press("tab", cx);
    press("enter", cx);
    draw(cx);
    assert!(details_open(&view, cx));

    press("tab", cx);
    press("enter", cx);
    wait_until(cx, |_| !fake.requests("fix_harness").is_empty());
    assert_eq!(
        fake.requests("fix_harness"),
        [json!({
            "type": "fix_harness",
            "harness": "codex",
            "action": {"action": "sign_in", "method": "browser"},
        })]
    );
}

#[gpui::test]
fn a_failed_turn_says_it_once_and_opens_diagnostics(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let raw = "claude exited with status 1: out of memory";
    attach(
        &model,
        failed_turn(TurnFailure::Crash { exit: Some(1) }, raw),
        TaskStatus::Failed {
            message: raw.to_owned(),
        },
        cx,
    );
    draw(cx);

    assert!(cx.debug_bounds("failure-1").is_some());
    assert_eq!(cx.debug_bounds("task-error"), None);
    assert!(!details_open(&view, cx));

    let open = cx.debug_bounds("details-1").unwrap();
    cx.simulate_click(
        open.origin + gpui::point(px(12.), px(8.)),
        Modifiers::none(),
    );
    draw(cx);
    assert!(details_open(&view, cx));

    let button = bounds("recover-diagnostics").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    let app = model.read_with(cx, |model, _| model.app().clone());
    assert_eq!(
        app.read_with(cx, |app, _| app.selection()),
        Some(Selection::Settings(SettingsSection::Diagnostics))
    );
}

/// An agent that stops on its own after a failed turn says something new.
#[gpui::test]
fn an_agent_that_stops_later_says_so_under_the_failed_turn(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(
        &model,
        failed_turn(TurnFailure::Other, "out of luck"),
        TaskStatus::Failed {
            message: "Claude stopped. Send a message to start it again.".to_owned(),
        },
        cx,
    );
    draw(cx);

    assert!(cx.debug_bounds("failure-1").is_some());
    assert!(cx.debug_bounds("task-error").is_some());
}

/// A note of what the user changed since doesn't bring the reason back.
#[gpui::test]
fn a_notice_after_a_failed_turn_leaves_it_said_once(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let raw = "Codex stopped before it was ready.";
    let mut history = failed_turn(TurnFailure::Other, raw);
    history.push(entry(
        3,
        EntryKind::Notice {
            text: "The model is GPT-6.3 Astra now.".to_owned(),
            remedy: None,
            cause: None,
        },
    ));
    attach(
        &model,
        history,
        TaskStatus::Failed {
            message: raw.to_owned(),
        },
        cx,
    );
    draw(cx);

    assert_eq!(cx.debug_bounds("task-error"), None);
}

#[gpui::test]
fn continue_on_a_failed_turn_sends_it_and_then_goes(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("send_message") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (_view, model, cx, kept) = task_view(cx);
    connect(&model, &fake, &kept, cx);
    attach(
        &model,
        failed_turn(
            TurnFailure::RateLimit { resets_at: None },
            "429 Too Many Requests",
        ),
        TaskStatus::Idle,
        cx,
    );
    draw(cx);

    let button = bounds("recover-continue").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());

    wait_until(cx, |_| !fake.requests("send_message").is_empty());
    assert_eq!(fake.requests("send_message")[0]["text"], json!("Continue"));
    draw(cx);
    model.read_with(cx, |model, _| assert!(model.timeline().user_wrote_after(1)));
}

#[gpui::test]
fn a_long_raw_error_stays_inside_the_card_in_the_smallest_window(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let long = format!("{EXPIRED} {}", "https://auth.example.com/oauth/".repeat(20));
    let mut history = failed_agent();
    history[3] = entry(
        4,
        EntryKind::ToolResult {
            call: "a1".to_owned(),
            output: long.clone(),
            failed: true,
            refused: false,
            cause: Some(cause(TurnFailure::NotSignedIn, &long)),
        },
    );
    attach(&model, history, TaskStatus::Idle, cx);
    cx.simulate_resize(size(px(400.), px(600.)));
    draw(cx);
    let card = cx.debug_bounds("subagent-1").unwrap();
    cx.simulate_click(card.center(), Modifiers::none());
    draw(cx);
    let details = cx.debug_bounds("details-1").unwrap();
    cx.simulate_click(
        details.origin + gpui::point(px(12.), px(8.)),
        Modifiers::none(),
    );
    draw(cx);

    let details = cx.debug_bounds("details-1").unwrap();
    let card = cx.debug_bounds("subagent-1").unwrap();
    assert!(details.size.height > px(40.), "{details:?}");
    assert!(
        details.left() >= card.left() && details.right() <= card.right(),
        "{card:?} {details:?}"
    );
}
