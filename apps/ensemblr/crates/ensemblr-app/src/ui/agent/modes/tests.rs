//! The modes' views against a fake daemon or none (phase 11, part A): a
//! draft tab's Plan Mode reaching the Session it opens, the review bar
//! following the plan, the queue's panel absent while the queue is empty.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::{
    JobState, JobView, SessionDetail, SessionState, SessionSummary, WorkspacesEvent,
};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::paths::Places;
use ensemblr_core::plan::{PlanRecord, PlanState};
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::{HarnessId, SessionId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::json;

use super::{QueuePanel, open_file, plan_bar, run};
use crate::command::agent::AgentCommand;
use crate::model::View;
use crate::model::agent::modes::Review;
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::agent::modes::{Queue, facts};
use crate::state::app::{AppState, Feed};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::main_window::MainWindow;

/// A Session of Workspace 1 in `state`.
fn session(n: u128, state: SessionState) -> SessionSummary {
    SessionSummary::new(
        SessionId::from_uuid(uuid::Uuid::from_u128(
            0x0196_0000_0000_7000_8000_0000_0000_0000 + n,
        )),
        workspace_id(1),
        HarnessId::ClaudeCode,
        None,
        state,
    )
}

/// The chat tabs of `app` in a window of their own.
fn window<'a>(
    app: &Entity<AppState>,
    cx: &'a mut TestAppContext,
) -> (Entity<ChatTabsView>, &'a mut VisualTestContext) {
    let app = app.clone();
    let made: Rc<RefCell<Option<Entity<ChatTabsView>>>> = Rc::default();
    let kept = Rc::clone(&made);
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        let chat = cx.new(|cx| ChatTabsView::new(app, &layout, cx));
        *kept.borrow_mut() = Some(chat.clone());
        gpui::base::Root::new(chat, window, cx)
    });
    cx.run_until_parked();
    let chat = made.borrow_mut().take().unwrap();
    (chat, cx)
}

/// Runs the window until `done` holds, as the fake answers in real time.
fn settle(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let started = std::time::Instant::now();
    while !done(cx) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the window never got there"
        );
        std::thread::sleep(Duration::from_millis(5));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn a_draft_tabs_plan_mode_opens_the_session_planning(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let workspaces = json!([serde_json::to_value(workspace(1, 1, "One")).unwrap()]);
    let projects = json!([serde_json::to_value(project(1, "ensemblr")).unwrap()]);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => json!({"ok": {
            "type": "workspaces_subscribed",
            "projects": projects,
            "workspaces": workspaces,
            "sessions": [],
            "harnesses": [],
        }}),
        Some("start_session") => json!({"err": {"code": "no_live_workspace"}}),
        _ => done(),
    });
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-modes-places");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().workspaces().count() == 1)
    });
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    let (chat, cx) = window(&app, cx);

    cx.update(|window, cx| run(AgentCommand::TogglePlanMode, &app, &chat, window, cx));
    cx.run_until_parked();
    let tab = cx.update(|_, cx| crate::state::agent::modes::open_tab(&app, cx).map(|(_, tab)| tab));
    assert!(
        matches!(tab, Some(TabKey::Draft(_))),
        "the new chat is a draft tab"
    );
    let modes = cx.update(|_, cx| app.read(cx).chat().drafts[&tab.unwrap()].modes);
    assert_eq!(
        modes,
        SessionModes {
            plan: true,
            afk: false
        }
    );

    let composer = cx
        .update(|_, cx| chat.read(cx).composer().cloned())
        .unwrap();
    cx.update(|window, cx| composer.update(cx, |composer, cx| composer.focus(window, cx)));
    cx.simulate_input("map the parser");
    cx.simulate_keystrokes("enter");
    settle(cx, |_| !fake.requests("start_session").is_empty());

    assert_eq!(
        fake.requests("start_session")[0]["modes"],
        json!({"plan": true, "afk": false})
    );
    drop(runtime);
}

#[gpui::test]
fn the_review_bar_shows_and_holds_sending_while_a_plan_waits(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let waiting = SessionSummary {
        modes: SessionModes {
            plan: true,
            afk: false,
        },
        ..session(1, SessionState::AwaitingPlanReview)
    };
    let id = waiting.id;
    let mut state = AppState::offline();
    state.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(1, "ensemblr")],
        workspaces: vec![workspace(1, 1, "One")],
        sessions: vec![waiting.clone()],
        harnesses: Vec::new(),
    }));
    let app = cx.new(|_| state.selecting(workspace_id(1)));
    let (chat, cx) = window(&app, cx);
    let detail = |state| SessionDetail {
        plan: Some(PlanRecord {
            path: ".context/plans/20261025-1400-map-the-parser.md".to_owned(),
            title: "Map the parser".to_owned(),
            revision: 1,
            state,
        }),
        ..SessionDetail::default()
    };
    let timeline = cx.new(|_| {
        SessionTimeline::with_rows(id, Vec::new(), Vec::new(), Some(detail(PlanState::Pending)))
    });
    let tabs = cx.update(|_, cx| chat.read(cx).current().cloned()).unwrap();
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx)));
    cx.update(|window, cx| chat.update(cx, |chat, cx| chat.build_views(window, cx)));
    cx.run_until_parked();
    let view = cx
        .update(|_, cx| chat.read(cx).composer().cloned())
        .unwrap();
    let composer = cx.update(|_, cx| view.read(cx).state().clone());

    let shown = cx.update(|_, cx| {
        (
            plan_bar(&composer, cx).is_some(),
            facts(&composer, cx).review,
        )
    });
    assert_eq!(
        shown,
        (
            true,
            Some(Review::Pending {
                title: "Map the parser".to_owned(),
                revision: Some(1),
            })
        )
    );

    // The bar says sending waits: ↵ keeps the draft, for Approve to carry,
    // and says why.
    cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.fill("Use the old parser's tests", window, cx);
            view.send(ensemblr_core::followup::SendHow::Auto, window, cx);
        });
    });
    cx.run_until_parked();
    let held = cx.update(|_, cx| {
        (
            composer.read(cx).draft(cx).message.compose(),
            composer.read(cx).problem().map(ToString::to_string),
        )
    });
    assert_eq!(
        held,
        (
            "Use the old parser's tests".to_owned(),
            Some(crate::strings::agent::modes::LOCKED.get().to_owned())
        )
    );

    // The timeline draws again on its own, as it does while a turn streams,
    // reusing the composer's cached frame: the composer still draws its own
    // changes after that (docs/gpui.md §Cached views).
    let timeline_view = cx
        .update(|_, cx| chat.read(cx).timeline_view().cloned())
        .unwrap();
    cx.update(|_, cx| timeline_view.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();

    // The user refines elsewhere (the CLI): only the Session's state moves,
    // which the composer's own facts don't follow; the watch draws it.
    let before = cx.update(|_, cx| view.read(cx).renders());
    cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            let idle = SessionSummary {
                state: SessionState::Idle,
                ..waiting
            };
            app.receive(
                Feed::Event(WorkspacesEvent::SessionsChanged(vec![idle])),
                cx,
            );
        });
    });
    cx.run_until_parked();
    let after = cx.update(|_, cx| (plan_bar(&composer, cx).is_some(), view.read(cx).renders()));
    assert!(!after.0, "the bar stays once the plan no longer waits");
    assert!(after.1 > before, "the composer didn't draw the change");
}

#[gpui::test]
fn the_queue_panel_is_absent_while_empty(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    let queue = cx.update(|cx| Queue::showing(Vec::new(), cx));
    let (panel, cx) = cx.add_window_view(|_, cx| QueuePanel::new(app.clone(), cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("compute-queue").is_none(),
        "an empty queue shows"
    );

    let job = JobView {
        id: JobId::from_uuid(uuid::Uuid::from_u128(7)),
        owner: JobOwner::Workspace {
            workspace: workspace_id(1),
        },
        session: None,
        label: "cargo test".to_owned(),
        command: "cargo test".to_owned(),
        state: JobState::Queued { position: 1 },
        queued_at: 0,
        log: ".context/compute-queue/7.log".to_owned(),
    };
    cx.update(|_, cx| queue.update(cx, |queue, cx| queue.receive(vec![job], cx)));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("compute-queue").is_some(),
        "a queued job doesn't show"
    );

    cx.update(|_, cx| queue.update(cx, |queue, cx| queue.receive(Vec::new(), cx)));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("compute-queue").is_none(),
        "the panel stays once the queue empties"
    );
    drop(panel);
}

#[gpui::test]
fn opening_a_job_log_selects_its_workspace_and_shows_the_preview(cx: &mut TestAppContext) {
    use gpui::base::Root;

    FakeDaemon::allow(cx);
    let workspaces = json!([workspace(1, 1, "One"), workspace(2, 1, "Two")]);
    let projects = json!([project(1, "ensemblr")]);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => json!({"ok": {
            "type": "workspaces_subscribed",
            "projects": projects,
            "workspaces": workspaces,
            "sessions": [],
            "harnesses": [],
        }}),
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-open-job-log");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(|cx| Prefs::offline(&app, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().live().count() == 2)
    });
    app.update(cx, |app, cx| app.select(workspace_id(2), cx));
    let (root, cx) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
        Root::new(main, window, cx)
    });
    cx.run_until_parked();

    let job = JobView {
        id: JobId::from_uuid(uuid::Uuid::from_u128(7)),
        owner: JobOwner::Workspace {
            workspace: workspace_id(1),
        },
        session: None,
        label: "check".to_owned(),
        command: "just check".to_owned(),
        state: JobState::Running { started_at: 0 },
        queued_at: 0,
        log: ".context/compute-queue/7.log".to_owned(),
    };
    cx.update(|window, cx| open_file(&app, workspace_id(1), &job.log, window.window_handle(), cx));
    cx.run_until_parked();

    cx.update(|_, cx| {
        assert_eq!(app.read(cx).view(), View::Workspace);
        assert_eq!(app.read(cx).selected(), Some(workspace_id(1)));
        let main = root
            .read(cx)
            .view()
            .clone()
            .downcast::<MainWindow>()
            .unwrap();
        let tabs = main.read(cx).chat().read(cx).current().unwrap().read(cx);
        assert_eq!(tabs.workspace(), workspace_id(1));
        let preview = tabs.previews().shown_preview().unwrap();
        assert_eq!(
            preview.path(),
            Some(&ensemblr_core::RepoPath::parse(&job.log).unwrap())
        );
    });
}
