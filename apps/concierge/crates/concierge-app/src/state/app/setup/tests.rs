//! The Setup screen: when it shows, how it checks again and how it signs
//! in, against a fake daemon.

use std::sync::{Arc, Mutex, PoisonError};

use concierge_client::{ClaudeCheck, ClaudeStatus, InstallWay, SetupCheck, SignInMethod};
use concierge_core::Harness;
use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::model::failure::SignIn;
use crate::model::fix::Fix;
use crate::model::setup::POLL;
use crate::model::status::Connection;
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

/// What the fake says `claude` is in the state named `state`: a `ClaudeCheck` as
/// the wire carries it. Returns it.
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
        "fixes": {"install_ways": [], "install": null},
        "restarting": false,
    })
}

/// What the fake says Codex and Pi are: a `HarnessCheck` each as the wire
/// carries it. `codex` is a status word, `missing` for not installed.
fn harnesses(codex: &str) -> Value {
    let found = |state: &str| state != "missing";
    json!([
        {
            "harness": "codex",
            "status": {"state": codex},
            "program": found(codex).then_some("/home/ada/.local/bin/codex"),
            "version": found(codex).then_some("0.163.0"),
            "oldest_supported": "0.163.0",
            "outdated": false,
            "sign_in": null,
            "restarting": false,
        },
        {
            "harness": "pi",
            "status": {"state": "missing"},
            "program": null,
            "version": null,
            "oldest_supported": "1.3.0",
            "outdated": false,
            "sign_in": null,
            "restarting": false,
        },
    ])
}

/// A `SetupCheck` as the wire carries it: `claude`, and Codex as `codex`
/// says, with no Pi.
fn setup_check(claude: &Value, codex: &str) -> Value {
    json!({"claude": claude, "harnesses": harnesses(codex)})
}

/// A fake daemon that answers `check_setup` with whatever `answer` holds
/// at the time, starts sign-ins, and refuses the rest. An answer that is
/// only a `ClaudeCheck` has Codex and Pi missing.
fn daemon(answer: &Arc<Mutex<Value>>) -> FakeDaemon {
    let answer = Arc::clone(answer);
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("check_setup") => {
            let check = answer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let check = if check.get("claude").is_some() {
                check
            } else {
                setup_check(&check, "missing")
            };
            json!({"ok": {"type": "setup", "check": check}})
        }
        Some("fix_harness") => done(),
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
            app.claude().is_some() && !app.is_checking_setup()
        })
    });
}

/// What the Setup screen offers first.
#[derive(Debug, PartialEq, Eq)]
enum Action {
    Install,
    SignIn,
    Restarting(Harness),
}

fn shown(app: &Entity<AppState>, cx: &TestAppContext) -> Option<Action> {
    app.read_with(cx, |app, _| {
        app.setup()
            .map(|setup| match (setup.restarting, &setup.cards[0].fix) {
                (Some(harness), _) => Action::Restarting(harness),
                (None, Some(Fix::Install { .. })) => Action::Install,
                (None, Some(Fix::SignIn { .. })) => Action::SignIn,
                (None, other) => panic!("not offered by Claude Code's card: {other:?}"),
            })
    })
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
fn the_screen_checks_again_on_a_timer_and_moves_on_once_claude_is_signed_in(
    cx: &mut TestAppContext,
) {
    let answer = Arc::new(Mutex::new(claude("logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);
    assert_eq!(fake.requests("check_setup").len(), 1);

    // The user signs in from a terminal.
    set(&answer, claude("ready"));
    cx.executor().advance_clock(POLL);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.claude()
                .is_some_and(|check| check.status == ClaudeStatus::Ready)
        })
    });

    assert_eq!(fake.requests("check_setup").len(), 2);
    assert_eq!(shown(&app, cx), None);
    // Once it is gone, the screen stops asking.
    cx.executor().advance_clock(POLL * 3);
    cx.run_until_parked();
    assert_eq!(fake.requests("check_setup").len(), 2);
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

    assert_eq!(fake.requests("check_setup").len(), 1);
    // Opening it again asks at once, and goes on asking.
    app.update(cx, |app, cx| app.note_main_window(true, cx));
    answered(&app, cx);
    assert_eq!(fake.requests("check_setup").len(), 2);
}

#[gpui::test]
fn coming_back_to_the_window_checks_again_only_while_something_is_left_to_fix(
    cx: &mut TestAppContext,
) {
    let answer = Arc::new(Mutex::new(claude("ready")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, AppState::check_setup_on_return);
    cx.run_until_parked();
    assert_eq!(fake.requests("check_setup").len(), 1);

    app.update(cx, |app, cx| {
        let mut missing = app.claude().cloned().unwrap();
        missing.status = ClaudeStatus::Missing;
        app.setup_checked(
            Ok(SetupCheck {
                claude: missing,
                harnesses: Vec::new(),
            }),
            cx,
        );
        app.check_setup_on_return(cx);
    });
    answered(&app, cx);

    assert_eq!(fake.requests("check_setup").len(), 2);
    assert_eq!(shown(&app, cx), None);
}

#[gpui::test]
fn signing_in_asks_the_daemon_for_the_chosen_account_and_checks_again(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, |app, cx| {
        app.sign_in_harness(Harness::ClaudeCode, SignInMethod::Console, cx);
    });
    wait_until(cx, |_| fake.requests("check_setup").len() == 2);

    assert_eq!(
        fake.requests("fix_harness"),
        [json!({
            "type": "fix_harness",
            "harness": "claude-code",
            "action": {"action": "sign_in", "method": "console"},
        })]
    );
    app.read_with(cx, |app, _| {
        assert!(!app.is_fixing(Harness::ClaudeCode));
        assert_eq!(app.error(), None);
    });
}

/// What the fake says while `claude`, whose login ran out, signs in again.
fn renewing() -> Value {
    let mut check = claude("ready");
    check["sign_in"] = json!({"state": "waiting", "method": "subscription", "lines": []});
    check
}

/// Where the sign-in of Claude Code stands for a failure of long ago.
fn sign_in_of_claude(app: &Entity<AppState>, cx: &TestAppContext) -> SignIn {
    app.read_with(cx, |app, _| app.sign_in_after(Harness::ClaudeCode, 1))
}

/// Starts Claude Code's sign-in in `app`.
fn sign_in_to_claude(app: &Entity<AppState>, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| {
        app.sign_in_harness(Harness::ClaudeCode, SignInMethod::Subscription, cx);
    });
}

/// A sign-in that ends counts from when it is seen; one the user stopped
/// doesn't count at all.
#[gpui::test]
fn a_sign_in_that_worked_is_remembered_and_one_the_user_stopped_isnt(cx: &mut TestAppContext) {
    for (stops, after) in [(false, SignIn::Done), (true, SignIn::Needed)] {
        let answer = Arc::new(Mutex::new(claude("ready")));
        let fake = daemon(&answer);
        let (app, _runtime) = connected(&fake, cx);
        answered(&app, cx);
        set(&answer, renewing());
        sign_in_to_claude(&app, cx);
        wait_until(cx, |cx| sign_in_of_claude(&app, cx) == SignIn::Shown);

        set(&answer, claude("ready"));
        if stops {
            app.update(cx, |app, cx| app.stop_sign_in(Harness::ClaudeCode, cx));
        } else {
            app.update(cx, AppState::check_setup);
        }
        wait_until(cx, |cx| sign_in_of_claude(&app, cx) != SignIn::Shown);

        assert_eq!(sign_in_of_claude(&app, cx), after);
        let later = app.read_with(cx, |app, _| {
            app.sign_in_after(Harness::ClaudeCode, u64::MAX)
        });
        assert_eq!(later, SignIn::Needed);
    }
}

#[gpui::test]
fn a_sign_in_done_before_the_first_check_counts(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("ready")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);
    assert_eq!(sign_in_of_claude(&app, cx), SignIn::Needed);

    sign_in_to_claude(&app, cx);
    wait_until(cx, |cx| sign_in_of_claude(&app, cx) == SignIn::Done);
}

/// Claude Code that can't say whether it is signed in hasn't said that it is.
#[gpui::test]
fn a_sign_in_counts_only_once_the_harness_is_ready(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("ready")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);
    let mut unsure = claude("unknown");
    unsure["status"]["message"] = json!("it didn't answer");
    set(&answer, unsure);

    sign_in_to_claude(&app, cx);
    wait_until(cx, |_| fake.requests("check_setup").len() == 2);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| !app.is_checking_setup())
    });
    assert_eq!(sign_in_of_claude(&app, cx), SignIn::Needed);

    set(&answer, claude("ready"));
    app.update(cx, AppState::check_setup);
    wait_until(cx, |cx| sign_in_of_claude(&app, cx) == SignIn::Done);
}

#[gpui::test]
fn a_harness_this_machine_lacks_has_no_sign_in(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("ready")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    let codex = app.read_with(cx, |app, _| app.sign_in_after(Harness::Codex, 1));

    assert_eq!(codex, SignIn::Unavailable);
}

/// Uses `cx` to verify the localized failure when a discovered Harness cannot start.
#[gpui::test]
fn a_sign_in_that_cannot_start_says_why_in_the_users_language(cx: &mut TestAppContext) {
    let _language = ensemblr_lang::serial();
    let check = setup_check(&claude("logged_out"), "missing");
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("check_setup") => json!({"ok": {"type": "setup", "check": check}}),
        Some("fix_harness") => json!({"err": {
            "kind": "internal",
            "message": "Couldn't run /opt/claude: No such file or directory (os error 2)",
            "sign_in": {
                "why": "not_launched",
                "program": "/opt/claude",
                "detail": "No such file or directory (os error 2)",
            },
        }}),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    ensemblr_lang::set(ensemblr_lang::Language::German);
    app.update(cx, |app, cx| {
        app.sign_in_harness(Harness::ClaudeCode, SignInMethod::Subscription, cx);
    });
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.error().is_some()));
    ensemblr_lang::set(ensemblr_lang::Language::English);

    let said = app.read_with(cx, |app, _| app.error().map(ToString::to_string));
    let said = said.unwrap_or_default();
    assert!(
        said.contains(
            "/opt/claude konnte nicht ausgeführt werden: No such file or directory (os error 2)"
        ),
        "{said}"
    );
    assert!(!said.contains("Couldn't"), "{said}");
}

#[gpui::test]
fn a_failed_check_keeps_the_screen_and_says_why(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("missing")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, |app, cx| {
        app.setup_checked(Err("the request timed out".to_owned()), cx);
    });

    assert_eq!(shown(&app, cx), Some(Action::Install));
    app.read_with(cx, |app, _| {
        assert_eq!(*app.connection(), Connection::Ready);
        assert_eq!(app.notices()[0].title, "Couldn't check Claude Code.");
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
        app.setup_checked(
            Ok(SetupCheck {
                claude: restarting,
                harnesses: Vec::new(),
            }),
            cx,
        );
        app.receive(
            ListFeed::Event(concierge_client::TaskListEvent::Disconnected),
            cx,
        );
    });

    assert_eq!(
        shown(&app, cx),
        Some(Action::Restarting(Harness::ClaudeCode))
    );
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

#[gpui::test]
fn a_ready_codex_leaves_the_main_window_open_without_claude(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(setup_check(&claude("missing"), "ready")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);

    answered(&app, cx);

    assert_eq!(shown(&app, cx), None);
    app.read_with(cx, |app, _| assert_eq!(app.notices(), []));
}

#[gpui::test]
fn a_new_chat_starts_while_only_codex_is_ready(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(setup_check(&claude("missing"), "ready")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    let refused = app.update(cx, AppState::refuse_while_setting_up);

    assert!(!refused);
}

#[gpui::test]
fn a_signed_out_codex_without_claude_keeps_the_setup_screen(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(setup_check(&claude("missing"), "logged_out")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);

    answered(&app, cx);

    assert_eq!(shown(&app, cx), Some(Action::Install));
    app.read_with(cx, |app, _| {
        let setup = app.setup().unwrap();
        assert_eq!(setup.cards[1].status, "Not signed in");
    });
}

#[gpui::test]
fn installing_asks_the_daemon_for_the_chosen_way_and_checks_again(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("missing")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.update(cx, |app, cx| {
        app.install_harness(Harness::Codex, InstallWay::Homebrew, cx);
    });
    wait_until(cx, |_| fake.requests("check_setup").len() == 2);

    assert_eq!(
        fake.requests("fix_harness"),
        [json!({
            "type": "fix_harness",
            "harness": "codex",
            "action": {"action": "install", "way": "homebrew"},
        })]
    );
    app.read_with(cx, |app, _| {
        assert!(!app.is_fixing(Harness::Codex));
        assert_eq!(app.error(), None);
    });
}

#[gpui::test]
fn show_details_opens_and_closes_for_one_harness(cx: &mut TestAppContext) {
    let answer = Arc::new(Mutex::new(claude("missing")));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);

    app.update(cx, |app, cx| app.toggle_details(Harness::Codex, cx));
    app.read_with(cx, |app, _| {
        assert!(app.details_open(Harness::Codex));
        assert!(!app.details_open(Harness::ClaudeCode));
    });
    app.update(cx, |app, cx| app.toggle_details(Harness::Codex, cx));
    app.read_with(cx, |app, _| assert!(!app.details_open(Harness::Codex)));
}

#[gpui::test]
fn a_running_install_keeps_the_app_asking_while_the_screen_is_up(cx: &mut TestAppContext) {
    let mut running = claude("missing");
    running["fixes"] = json!({
        "install_ways": ["vendor"],
        "install": {"state": "running", "way": "vendor", "lines": ["Downloading"]},
    });
    let answer = Arc::new(Mutex::new(running));
    let fake = daemon(&answer);
    let (app, _runtime) = connected(&fake, cx);
    answered(&app, cx);

    app.read_with(cx, |app, _| assert!(app.fix_running()));
}
