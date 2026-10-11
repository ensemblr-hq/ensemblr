//! The Setup screen: when it shows, how it checks again and how it signs
//! in, against a fake daemon.

use std::sync::{Arc, Mutex, PoisonError};

use concierge_client::{ClaudeCheck, ClaudeStatus, SignInMethod};
use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::model::setup::{Action, POLL};
use crate::model::status::Connection;
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

/// What the fake says `claude` is: a `ClaudeCheck` as the wire carries it.
fn claude(state: &str) -> Value {
    let found = state != "missing";
    json!({
        "status": {"state": state},
        "program": found.then_some("/home/ada/.local/bin/claude"),
        "version": found.then_some("2.1.296"),
        "oldest_supported": "2.1.290",
        "outdated": false,
        "account": (state == "ready").then(|| json!({
            "method": {"kind": "claude_ai"},
            "email": "ada@example.com",
            "organization": null,
            "subscription": "max",
        })),
        "sign_in": null,
        "restarting": false,
    })
}

/// A fake daemon that answers `check_claude` with whatever `answer` holds
/// at the time, starts sign-ins, and refuses the rest.
fn daemon(answer: &Arc<Mutex<Value>>) -> FakeDaemon {
    let answer = Arc::clone(answer);
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("check_claude") => {
            let check = answer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            json!({"ok": {"type": "claude", "check": check}})
        }
        Some("sign_in_claude" | "cancel_sign_in") => done(),
        _ => refused("unsupported", "not in this test"),
    })
}

/// An app connected to `fake`, with a Main window open, before it has
/// heard back about `claude`.
fn connected(fake: &FakeDaemon, cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
    let (app, runtime) = super::super::tests::connected(fake, cx);
    app.update(cx, |app, cx| app.note_main_window(true, cx));
    (app, runtime)
}

fn answered(app: &Entity<AppState>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.claude().is_some() && !app.is_checking_claude()
        })
    });
}

fn shown(app: &Entity<AppState>, cx: &TestAppContext) -> Option<Action> {
    app.read_with(cx, |app, _| app.setup().map(|setup| setup.action))
}

fn set(answer: &Arc<Mutex<Value>>, value: Value) {
    *answer.lock().unwrap_or_else(PoisonError::into_inner) = value;
}

#[gpui::test]
fn a_missing_claude_shows_the_setup_screen_once_the_daemon_says_so(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("missing")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);

    // Nothing to show before the answer, so a set-up launch never flashes it.
    assert_eq!(shown(&app, cx), None);
    answered(&app, cx);

    assert_eq!(shown(&app, cx), Some(Action::Install));
    // The setup screen says it; no notice repeats it.
    app.read_with(cx, |app, _| assert_eq!(app.notices(), []));
}

#[gpui::test]
fn a_signed_out_claude_offers_to_sign_in(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);

    answered(&app, cx);

    assert_eq!(shown(&app, cx), Some(Action::SignIn { failed: None }));
}

#[gpui::test]
fn a_ready_or_unknown_claude_leaves_the_main_window_as_it_is(cx: &mut TestAppContext) {
    let mut unknown = claude("ready");
    unknown["status"] = json!({"state": "unknown", "message": "claude auth status timed out"});
    for check in [claude("ready"), unknown] {
        let answer = Arc::new(Mutex::new(check));
        let fake = daemon(&answer);
        let (app, _runtime) = connected(&fake, cx);

        answered(&app, cx);

        assert_eq!(shown(&app, cx), None);
    }
}

#[gpui::test]
fn the_screen_checks_again_on_a_timer_and_moves_on_once_claude_is_signed_in(
    cx: &mut TestAppContext,
) {
    let answer = Arc::new(Mutex::new(claude("logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);
    assert_eq!(fake.requests("check_claude").len(), 1);

    // The user signs in from a terminal.
    set(&answer, claude("ready"));
    cx.executor().advance_clock(POLL);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.claude()
                .is_some_and(|check| check.status == ClaudeStatus::Ready)
        })
    });

    assert_eq!(fake.requests("check_claude").len(), 2);
    assert_eq!(shown(&app, cx), None);
    // Once it is gone, the screen stops asking.
    cx.executor().advance_clock(POLL * 3);
    cx.run_until_parked();
    assert_eq!(fake.requests("check_claude").len(), 2);
}

#[gpui::test]
fn closing_the_main_window_stops_the_screen_asking(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, |app, cx| app.note_main_window(false, cx));
    cx.executor().advance_clock(POLL * 3);
    cx.run_until_parked();

    assert_eq!(fake.requests("check_claude").len(), 1);
    // Opening it again asks at once, and goes on asking.
    app.update(cx, |app, cx| app.note_main_window(true, cx));
    answered(&app, cx);
    assert_eq!(fake.requests("check_claude").len(), 2);
}

#[gpui::test]
fn coming_back_to_the_window_checks_again_only_while_something_is_left_to_fix(
    cx: &mut TestAppContext,
) {
    let answer = Arc::new(Mutex::new(claude("ready")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, AppState::check_claude_on_return);
    cx.run_until_parked();
    assert_eq!(fake.requests("check_claude").len(), 1);

    app.update(cx, |app, cx| {
        let mut missing = app.claude().cloned().unwrap();
        missing.status = ClaudeStatus::Missing;
        app.claude_checked(Ok(missing), cx);
        app.check_claude_on_return(cx);
    });
    answered(&app, cx);

    assert_eq!(fake.requests("check_claude").len(), 2);
    assert_eq!(shown(&app, cx), None);
}

#[gpui::test]
fn signing_in_asks_the_daemon_for_the_chosen_account_and_checks_again(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, |app, cx| app.sign_in_claude(SignInMethod::Console, cx));
    wait_until(cx, |_| fake.requests("check_claude").len() == 2);

    assert_eq!(
        fake.requests("sign_in_claude"),
        [json!({"type": "sign_in_claude", "method": "console"})]
    );
    app.read_with(cx, |app, _| {
        assert!(!app.is_signing_in());
        assert_eq!(app.error(), None);
    });
}

#[gpui::test]
fn a_failed_check_keeps_the_screen_and_says_why(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("missing")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, |app, cx| {
        app.claude_checked(Err("the request timed out".to_owned()), cx);
    });

    assert_eq!(shown(&app, cx), Some(Action::Install));
    app.read_with(cx, |app, _| {
        assert_eq!(*app.connection(), Connection::Ready);
        assert_eq!(
            app.notices()[0].title,
            "Concierge couldn't ask its daemon about Claude Code."
        );
    });
}

#[gpui::test]
fn a_check_that_answers_after_a_restart_keeps_the_screen_until_then(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("missing")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);
    let restarting: ClaudeCheck = {
        let mut check = claude("logged_out");
        check["restarting"] = json!(true);
        serde_json::from_value(check).unwrap()
    };

    app.update(cx, |app, cx| {
        app.claude_checked(Ok(restarting), cx);
        app.receive(
            ListFeed::Event(concierge_client::TaskListEvent::Disconnected),
            cx,
        );
    });

    assert_eq!(shown(&app, cx), Some(Action::Restarting));
}

#[gpui::test]
fn a_new_chat_behind_the_setup_screen_is_refused_without_asking_the_daemon(
    cx: &mut TestAppContext,
) {
    let answer = Arc::new(Mutex::new(claude("logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, AppState::new_chat);

    app.read_with(cx, |app, _| {
        assert!(!app.is_creating());
        assert!(
            app.error()
                .is_some_and(|error| error.contains("isn't set up yet"))
        );
    });
    assert_eq!(fake.requests("create_task"), Vec::<Value>::new());
}
