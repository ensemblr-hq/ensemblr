//! The checks' state against a fake daemon (phase 20 §D): an Install or a
//! Sign-in starts and stops by request, the report's runs reach the views,
//! and git's check runs again by itself only while something shows it.

use std::time::Duration;

use ensemblr_client::TerminalInfo;
use ensemblr_core::HarnessId;
use ensemblr_core::setup::{
    CheckId, CheckProblem, CheckState, FixKind, FixRun, Program, RunState, SetupReport, Way,
};
use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
use gpui::base::Root;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::json;

use crate::model::dock::DockTab;
use crate::model::onboarding::testing::none_ready;
use crate::model::settings::{Pane, Route};
use crate::model::setup::{GIT_POLL, RECHECK_LIMIT, TERMINAL_POLL};
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::model::{Connection, View};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::retry::first_after_a_drop;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until, wait_until_window};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::state::setup::Setup;

/// The app and its checks, connected to a fake daemon that answers every
/// request but the subscriptions with "done".
fn connected(
    cx: &mut TestAppContext,
) -> (
    tokio::runtime::Runtime,
    FakeDaemon,
    Entity<AppState>,
    Entity<Setup>,
) {
    connected_with(cx, |_| done())
}

/// [`connected`] with `respond` answering every request but the
/// subscriptions, so a test can withhold or shape an answer, in `cx`. Returns
/// once the connection is up, since a request sent before that is lost, with
/// the client's runtime, the daemon, the app and its checks.
fn connected_with(
    cx: &mut TestAppContext,
    respond: impl Fn(&serde_json::Value) -> serde_json::Value + Send + Sync + 'static,
) -> (
    tokio::runtime::Runtime,
    FakeDaemon,
    Entity<AppState>,
    Entity<Setup>,
) {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        _ => respond(request),
    });
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| {
        AppState::connect(
            &io,
            crate::state::app::tests::places_in("ensemblr-app-test-setup-runs", fake.socket()),
            cx,
        )
    });
    cx.update(|cx| Prefs::start(&app, &io, cx));
    let setup = cx.read(|cx| Prefs::get(cx).expect("the start made it").setup.clone());
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.connection() == Connection::Ready)
    });
    (runtime, fake, app, setup)
}

fn git_missing() -> SetupReport {
    let mut report = none_ready();
    for check in &mut report.checks {
        if check.id == CheckId::Git {
            check.state = CheckState::Failed(CheckProblem::GitMissing);
        }
    }
    report
}

#[gpui::test]
fn starting_and_stopping_a_run_reaches_the_daemon(cx: &mut TestAppContext) {
    let (_runtime, fake, _app, setup) = connected(cx);

    wait_until(cx, |_| fake.requests("subscribe_workspaces").len() == 1);
    setup.update(cx, |setup, cx| {
        setup.start_fix(Program::Gh, FixKind::Install, Way::Homebrew, cx);
        setup.stop_fix(Program::Harness(HarnessId::ClaudeCode), cx);
    });
    wait_until(cx, |_| {
        fake.requests("start_fix").len() == 1 && fake.requests("stop_fix").len() == 1
    });

    let start = &fake.requests("start_fix")[0];
    assert_eq!(start["program"], json!({"program": "gh"}));
    assert_eq!(start["kind"], "install");
    assert_eq!(start["way"], "homebrew");
    assert_eq!(
        fake.requests("stop_fix")[0]["program"],
        json!({"program": "harness", "harness": "claude-code"})
    );
}

#[gpui::test]
fn stop_runs_ends_only_the_runs_that_go_on(cx: &mut TestAppContext) {
    let (_runtime, fake, _app, setup) = connected(cx);
    wait_until(cx, |_| fake.requests("subscribe_workspaces").len() == 1);
    let run = |program, state| FixRun {
        program,
        kind: FixKind::SignIn,
        way: Way::Vendor,
        state,
        details: Vec::new(),
    };
    let mut report = none_ready();
    report.runs = vec![
        run(Program::Gh, RunState::WaitingForBrowser),
        run(
            Program::Harness(HarnessId::Codex),
            RunState::Failed {
                message: "Sign-in didn't finish.".to_owned(),
                why: None,
                lines: Vec::new(),
            },
        ),
    ];

    setup.update(cx, |setup, cx| {
        setup.receive(report, cx);
        assert!(setup.any_run_active());
        setup.stop_runs(cx);
    });
    wait_until(cx, |_| !fake.requests("stop_fix").is_empty());

    let stopped = fake.requests("stop_fix");
    assert_eq!(stopped.len(), 1, "a failed run isn't stopped, just cleared");
    assert_eq!(stopped[0]["program"], json!({"program": "gh"}));
}

/// Checks that setup receives its report after its first subscription drops.
#[test]
fn the_checks_are_followed_when_their_first_subscription_is_dropped() {
    let report = serde_json::to_value(none_ready()).expect("a report serializes");
    let first = first_after_a_drop(
        json!({"ok": {"type": "setup_subscribed", "report": report}}),
        super::pump,
    );
    assert!(first.is_some());
}

#[gpui::test]
fn checking_again_restarts_a_setup_feed_that_ended(cx: &mut TestAppContext) {
    let (_runtime, fake, _app, setup) = connected_with(cx, |request| {
        if request["type"] == "subscribe_setup" {
            json!({"err": {"code": "unsupported"}})
        } else {
            done()
        }
    });
    wait_until(cx, |cx| {
        !fake.requests("subscribe_setup").is_empty()
            && setup.read_with(cx, |setup, _| setup.pump.is_none())
    });
    let before = fake.requests("subscribe_setup").len();

    setup.update(cx, |setup, cx| setup.recheck(None, cx));

    wait_until(cx, |_| fake.requests("subscribe_setup").len() > before);
}

/// How many times git's check was asked for again.
fn git_asks(fake: &FakeDaemon) -> usize {
    fake.requests("recheck_setup")
        .iter()
        .filter(|request| request["only"] == json!([{"check": "git"}]))
        .count()
}

#[gpui::test]
fn git_is_checked_again_only_while_the_github_step_shows_and_git_fails(cx: &mut TestAppContext) {
    let (_runtime, fake, app, setup) = connected(cx);
    wait_until(cx, |_| fake.requests("subscribe_workspaces").len() == 1);
    setup.update(cx, |setup, cx| setup.receive(git_missing(), cx));

    // Nothing shows git: no timer, however long it waits.
    cx.executor().advance_clock(GIT_POLL * 3);
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(git_asks(&fake), 0, "no view shows it");

    // The wizard reaches its GitHub step.
    app.update(cx, |app, cx| app.show(View::Onboarding, cx));
    setup.update(cx, |setup, cx| setup.set_wizard_on_forge(true, cx));
    // The timer starts once the poll's task has run.
    cx.run_until_parked();
    cx.executor()
        .advance_clock(GIT_POLL + Duration::from_millis(1));
    wait_until(cx, |_| git_asks(&fake) == 1);

    // Git appears: the next report ends the poll.
    setup.update(cx, |setup, cx| setup.receive(none_ready(), cx));
    cx.executor().advance_clock(GIT_POLL * 3);
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(git_asks(&fake), 1, "git passes");
}

#[gpui::test]
fn the_poll_ends_when_the_view_goes_away(cx: &mut TestAppContext) {
    let (_runtime, fake, app, setup) = connected(cx);
    wait_until(cx, |_| fake.requests("subscribe_workspaces").len() == 1);
    setup.update(cx, |setup, cx| setup.receive(git_missing(), cx));
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route::to(Pane::Diagnostics)), cx);
    });
    // The timer starts once the poll's task has run.
    cx.run_until_parked();
    cx.executor()
        .advance_clock(GIT_POLL + Duration::from_millis(1));
    wait_until(cx, |_| git_asks(&fake) == 1);

    app.update(cx, |app, cx| app.show(View::Board, cx));
    cx.executor().advance_clock(GIT_POLL * 3);
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(200));

    assert_eq!(git_asks(&fake), 1, "Diagnostics is gone");
}

#[gpui::test]
fn a_recheck_is_in_flight_until_the_check_finishes_again(cx: &mut TestAppContext) {
    let (_runtime, _fake, _app, setup) = connected(cx);
    let gh = [CheckId::GhInstalled, CheckId::GhSignedIn];
    setup.update(cx, |setup, cx| {
        setup.receive(none_ready(), cx);
        assert!(!setup.rechecking(&gh));
        setup.recheck(Some(gh.to_vec()), cx);
        assert!(setup.rechecking(&gh));
        assert!(!setup.rechecking(&[CheckId::Git]), "only the asked checks");

        let mut same = none_ready();
        same.runs.clear();
        setup.receive(same, cx);
        assert!(setup.rechecking(&gh), "an answer that changes nothing");

        let mut finished = none_ready();
        for check in &mut finished.checks {
            if gh.contains(&check.id) {
                check.checked_at_ms = check.checked_at_ms.map(|at| at + 1);
            }
        }
        setup.receive(finished, cx);
        assert!(!setup.rechecking(&gh), "the checks finished again");
    });
}

#[gpui::test]
fn a_recheck_with_no_daemon_is_never_in_flight(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let setup = cx.new(|cx| Setup::new(app, None, cx));
    setup.update(cx, |setup, cx| {
        setup.receive(none_ready(), cx);
        setup.recheck(Some(vec![CheckId::Git]), cx);
        assert!(!setup.rechecking(&[CheckId::Git]), "nothing was asked");
    });
}

/// A recheck counts as in flight until the limit after the ask, then stops
/// counting and the views are told, though no newer report came.
#[gpui::test]
fn a_recheck_stops_counting_once_the_limit_passes(cx: &mut TestAppContext) {
    let (_runtime, fake, _app, setup) = connected(cx);
    setup.update(cx, |setup, cx| {
        setup.receive(none_ready(), cx);
        setup.recheck(Some(vec![CheckId::Git]), cx);
        assert!(setup.rechecking(&[CheckId::Git]));
    });
    wait_until(cx, |_| !fake.requests("recheck_setup").is_empty());
    wait_until(cx, |cx| {
        cx.executor()
            .advance_clock(RECHECK_LIMIT + Duration::from_secs(1));
        setup.read_with(cx, |setup, _| !setup.rechecking(&[CheckId::Git]))
    });
}

/// A second ask for a check already tracked sends its request and changes
/// nothing: the entry, and so the one task that follows it, stay the first's.
#[gpui::test]
fn a_repeat_poll_of_a_tracked_check_tracks_nothing_new(cx: &mut TestAppContext) {
    let (_runtime, _fake, _app, setup) = connected(cx);
    setup.update(cx, |setup, cx| {
        setup.receive(none_ready(), cx);
        setup.recheck(Some(vec![CheckId::Git]), cx);
        let first = setup.rechecks[&CheckId::Git].token;
        let (_, fresh) = setup.note_rechecks(Some(&[CheckId::Git]));
        assert!(fresh.is_empty(), "the check is tracked already");
        setup.recheck(Some(vec![CheckId::Git]), cx);
        assert_eq!(setup.rechecks.len(), 1);
        assert_eq!(setup.rechecks[&CheckId::Git].token, first);
    });
}

#[gpui::test]
fn a_sign_in_is_not_run_in_another_environments_workspace(cx: &mut TestAppContext) {
    let remote = crate::state::app::tests::remote(cx);
    let setup = cx.new(|cx| Setup::new(remote.app.clone(), None, cx));
    let target = |cx: &mut TestAppContext, workspace| {
        remote.app.update(cx, |app, cx| app.select(workspace, cx));
        setup.read_with(cx, Setup::terminal_workspace)
    };
    assert_eq!(target(cx, workspace_id(2)), None);
    assert_eq!(target(cx, workspace_id(1)), Some(workspace_id(1)));
}

/// The Dock Shell the fake daemon starts for a sign-in.
const SIGN_IN_SHELL: &str = "0198a3b0-0000-7000-8000-00000000000f";

/// The app and its checks over Workspaces 1 and 2, the first selected, with
/// `terminal` answering each terminal request, and a window to toast in.
///
/// `cx` is the test's app context. Returns the client's runtime, the daemon,
/// the app, its checks and the window's context.
fn with_two_workspaces(
    cx: &mut TestAppContext,
    terminal: impl Fn(&serde_json::Value) -> serde_json::Value + Send + Sync + 'static,
) -> (
    tokio::runtime::Runtime,
    FakeDaemon,
    Entity<AppState>,
    Entity<Setup>,
    &mut VisualTestContext,
) {
    FakeDaemon::allow(cx);
    let projects = json!([serde_json::to_value(project(1, "ensemblr")).expect("serialises")]);
    let workspaces = json!([
        serde_json::to_value(workspace(1, 1, "One")).expect("serialises"),
        serde_json::to_value(workspace(2, 1, "Two")).expect("serialises"),
    ]);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&projects, &workspaces),
        Some("terminal") => terminal(request),
        _ => done(),
    });
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| {
        AppState::connect(
            &io,
            crate::state::app::tests::places_in("ensemblr-app-test-sign-in", fake.socket()),
            cx,
        )
    });
    cx.update(|cx| Prefs::start(&app, &io, cx));
    let setup = cx.read(|cx| Prefs::get(cx).expect("the start made it").setup.clone());
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store().workspace(workspace_id(2)).is_some()
        })
    });
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        Root::new(body, window, cx)
    });
    (runtime, fake, app, setup, cx)
}

/// Runs `glab auth login` from the checks, as a click in `cx`'s window does.
///
/// `setup` is the checks and `layout` keeps the Dock's tabs.
fn sign_in(setup: &Entity<Setup>, layout: &Entity<Layout>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let handle = window.window_handle();
        setup.update(cx, |setup, cx| {
            setup.run_in_terminal("glab auth login".to_owned(), handle, layout.clone(), cx);
        });
    });
}

/// How many toasts `cx`'s window holds.
fn toasts(cx: &mut VisualTestContext) -> usize {
    cx.run_until_parked();
    cx.update(|window, cx| window.notifications(cx).len())
}

#[gpui::test]
fn terminal_sign_in_names_the_original_workspace_after_selection_changes(cx: &mut TestAppContext) {
    let shell: TerminalId = SIGN_IN_SHELL.parse().expect("a terminal id");
    let started = serde_json::to_value(TerminalInfo {
        id: shell,
        kind: TerminalKind::Shell { ordinal: 1 },
        state: TerminalState::Running,
        title: None,
        prompt: None,
        port: None,
        restored: false,
        command: None,
        worktree: None,
    })
    .expect("serialises");
    let (_runtime, fake, app, setup, cx) =
        with_two_workspaces(cx, move |request| match request["request"].as_str() {
            Some("start") => {
                json!({"ok": {"type": "terminal", "answer": "started", "info": started}})
            }
            _ => json!({"ok": {"type": "terminal", "answer": "list", "terminals": []}}),
        });
    let layout = cx.new(|_| Layout::in_memory());

    sign_in(&setup, &layout, cx);
    app.update(cx, |app, cx| app.select(workspace_id(2), cx));
    wait_until(cx, |cx| {
        layout.read_with(cx, |layout, _| {
            layout.saved().dock_tabs.contains_key(&workspace_id(1))
        })
    });

    layout.read_with(cx, |layout, _| {
        assert_eq!(
            layout.saved().dock_tabs.get(&workspace_id(1)),
            Some(&DockTab::Terminal { terminal: shell })
        );
        assert_eq!(layout.saved().dock_tabs.get(&workspace_id(2)), None);
    });
    assert_eq!(toasts(cx), 1);
    cx.executor().advance_clock(TERMINAL_POLL);
    wait_until(cx, |_| !fake.requests("recheck_setup").is_empty());
    let starts: Vec<_> = fake
        .requests("terminal")
        .into_iter()
        .filter(|request| request["request"] == "start")
        .collect();
    assert_eq!(starts.len(), 1, "one command");
    assert_eq!(starts[0]["workspace"], json!(workspace_id(1)));
}

#[gpui::test]
fn failed_sign_in_terminal_shows_only_the_refusal(cx: &mut TestAppContext) {
    let (_runtime, _fake, _app, setup, cx) = with_two_workspaces(cx, |_| done());
    let layout = cx.new(|_| Layout::in_memory());

    sign_in(&setup, &layout, cx);
    wait_until_window(cx, |cx| toasts(cx) > 0);

    assert_eq!(toasts(cx), 1, "the refusal and no where-it-is message");
    layout.read_with(cx, |layout, _| {
        assert!(layout.saved().dock_tabs.is_empty());
    });
}
