use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ensemblr_client::{AutomationList, SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::{AutomationRef, HarnessId, SessionId};
use gpui::{AppContext as _, Context, Entity, Task, TestAppContext};
use serde_json::json;

use super::{Overviewed, follow_automations};
use crate::model::automation_machines::testing::env;
use crate::model::automations::overview::Now;
use crate::model::automations::testing::{command, declared, list};
use crate::model::workspaces::testing::{project_id, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

/// A list of Project `n` declaring `triage` in `state`.
fn triage(n: u128, state: AutomationState) -> AutomationList {
    let block = command("just triage", "1h");
    let mut list = list(vec![declared("triage", &block, state)], false);
    list.project = project_id(n);
    list
}

/// Sends `app` the list `list`, as its own daemon pushes it.
fn push(app: &mut AppState, list: AutomationList, cx: &mut Context<'_, AppState>) {
    app.receive(Feed::Event(WorkspacesEvent::AutomationsChanged(list)), cx);
}

/// Session `n` of the first Workspace, in `state`, showing `line`, started by a
/// pickup of Project 1.
fn pickup_session(n: u128, state: SessionState, line: &str) -> SessionSummary {
    let mut summary = SessionSummary::new(
        SessionId::from_uuid(uuid::Uuid::from_u128(n)),
        workspace_id(1),
        HarnessId::Fake,
        None,
        state,
    );
    line.clone_into(&mut summary.last_line);
    summary.started_by_automation = Some(AutomationRef {
        project: project_id(1),
        automation: "implement".parse().expect("an automation name"),
        run: ensemblr_core::AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
        pickup: true,
    });
    summary
}

/// The own app's Sessions as `sessions`.
fn say(app: &Entity<AppState>, sessions: Vec<SessionSummary>, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| {
        let event = WorkspacesEvent::SessionsChanged(sessions);
        app.receive(Feed::Event(event), cx);
    });
}

#[gpui::test]
fn each_machine_answers_and_a_list_pushed_meanwhile_stays(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::two_environments());

    app.update(cx, |app, cx| {
        assert!(app.automation_overview(0).reading);
        push(app, triage(1, AutomationState::On), cx);

        app.take_automation_overview(env(1), None, vec![triage(1, AutomationState::Off)], cx);
        app.take_automation_overview(env(2), None, vec![triage(101, AutomationState::Off)], cx);

        let overview = app.automation_overview(0);
        assert!(!overview.reading);
        assert_eq!(overview.repositories.len(), 2);
        assert!(app.declares_known(env(2)));
        let kept = app
            .store_for(env(1))
            .and_then(|store| store.automations(project_id(1)))
            .expect("the pushed list");
        assert_eq!(kept.automations[0].state, AutomationState::On);
    });
}

#[gpui::test]
fn a_late_answer_of_an_earlier_connection_is_dropped(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::two_environments());

    app.update(cx, |app, cx| {
        let earlier = app.ask_overview(env(2));
        let slot = app.environments.slot_of(env(2)).expect("the other");
        app.forget_declared(slot);
        app.forget_declared(Slot::Own);
        let now = app.ask_overview(env(2));

        app.take_automation_overview(
            env(2),
            Some(earlier),
            vec![triage(101, AutomationState::On)],
            cx,
        );

        assert!(!app.declares_known(env(2)));
        assert_eq!(app.overviewed.get(&env(2)), Some(&Overviewed::Asked(now)));
        let held = app.store_for(env(2)).expect("a store");
        assert_eq!(held.automations(project_id(101)), None);

        app.take_automation_overview(
            env(2),
            Some(now),
            vec![triage(101, AutomationState::On)],
            cx,
        );

        assert!(app.declares_known(env(2)));
    });
}

/// An app connected to `daemon`, on the runtime returned with it.
fn connected(
    daemon: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (tokio::runtime::Runtime, Entity<AppState>) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("a runtime");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join(format!(
        "ensemblr-app-test-automation-overview-{}",
        std::process::id()
    ));
    let places = ensemblr_core::paths::Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: daemon.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    (runtime, app)
}

#[gpui::test]
fn a_failed_read_is_asked_again(cx: &mut TestAppContext) {
    let asked = AtomicUsize::new(0);
    let daemon = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("automation") if request["op"] == "overview" => {
            if asked.fetch_add(1, Ordering::SeqCst) == 0 {
                done()
            } else {
                json!({"ok": {"type": "automation", "answer": "overview", "projects": []}})
            }
        }
        _ => done(),
    });
    let (_runtime, app) = connected(&daemon, cx);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.environments.own.is_ready())
    });
    let env = app.read_with(cx, |app, _| app.environments.own_key());

    app.update(cx, AppState::read_undeclared);

    wait_until(cx, |cx| {
        cx.executor().advance_clock(Duration::from_secs(5));
        app.read_with(cx, |app, _| app.declares_known(env))
    });
    let reads = daemon.requests("automation");
    let reads = reads.iter().filter(|request| request["op"] == "overview");
    assert_eq!(reads.count(), 2);
}

#[gpui::test]
fn the_overview_counts_work_from_the_sessions(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::two_environments());
    let mut stale = triage(1, AutomationState::On);
    stale.active_pickups = 2;
    app.update(cx, |app, cx| push(app, stale, cx));
    let now = |cx: &mut TestAppContext| {
        app.read_with(cx, |app, _| {
            app.automation_overview(0).repositories[0].now.clone()
        })
    };

    assert_eq!(now(cx), Now::Idle, "the list's own count is not read");

    say(
        &app,
        vec![pickup_session(1, SessionState::Running, "a")],
        cx,
    );

    assert_eq!(now(cx), Now::AtWork(1));
}

#[gpui::test]
fn the_stamp_moves_for_what_the_pages_draw_and_never_for_a_streamed_line(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::two_environments());
    let stamp = |cx: &mut TestAppContext| app.read_with(cx, |app, _| app.automations_stamp());
    say(
        &app,
        vec![pickup_session(1, SessionState::Running, "a")],
        cx,
    );
    let before = stamp(cx);

    say(
        &app,
        vec![pickup_session(1, SessionState::Running, "b")],
        cx,
    );
    assert_eq!(stamp(cx), before);

    app.update(cx, |app, cx| push(app, triage(1, AutomationState::On), cx));
    let listed = stamp(cx);
    assert_ne!(listed, before);

    app.update(cx, |app, _| {
        app.ask_overview(env(1));
    });
    assert_ne!(stamp(cx), listed);
}

/// A page that counts how often it was told its automations changed.
struct Page {
    changes: usize,
    _following: (gpui::Subscription, Task<()>),
}

#[gpui::test]
fn a_page_is_told_of_a_list_and_not_of_a_streamed_line(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::two_environments());
    say(
        &app,
        vec![pickup_session(1, SessionState::Running, "a")],
        cx,
    );
    let page = cx.new(|cx| Page {
        changes: 0,
        _following: follow_automations::<Page>(&app, |page, _| page.changes += 1, cx),
    });
    let changes = |cx: &mut TestAppContext| page.read_with(cx, |page, _| page.changes);

    say(
        &app,
        vec![pickup_session(1, SessionState::Running, "b")],
        cx,
    );
    assert_eq!(changes(cx), 0);

    app.update(cx, |app, cx| push(app, triage(1, AutomationState::On), cx));
    assert_eq!(changes(cx), 1);
}
