//! A real drag of a sidebar Task row, through gpui's mouse events and the
//! drawn rows, not the handlers called by hand: press on a row, move past
//! the drag threshold onto another, release.

use concierge_client::{ProjectInfo, TaskInfo, TaskStatus};
use concierge_core::{AccessLevel, AccountChoice, ApprovalMode, ProjectId};
use gpui::{AppContext as _, Modifiers, MouseButton, TestAppContext, VisualTestContext, point};
use serde_json::{Value, json};

use super::MainWindow;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

fn id(n: u8) -> String {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
}

fn task(n: u8, title: &str, place: i64) -> TaskInfo {
    TaskInfo {
        id: id(n).parse().unwrap(),
        title: Some(title.to_owned()),
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place,
        places: Vec::new(),
        account: AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

fn project() -> ProjectInfo {
    ProjectInfo {
        id: PROJECT.parse::<ProjectId>().unwrap(),
        name: "Taxes".to_owned(),
        folders: Vec::new(),
        read_only: Vec::new(),
        places: Vec::new(),
        conflicts: Vec::new(),
        account: AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    }
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Where the row titled `title` is drawn, its centre.
fn centre(cx: &mut VisualTestContext, title: &str) -> gpui::Point<gpui::Pixels> {
    // The selector must outlive the call; a test leaks a few bytes.
    let selector: &'static str = Box::leak(format!("sidebar-title-{title}").into_boxed_str());
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("no row titled {title}"))
        .center()
}

/// Drags the row titled `from` onto the one titled `to`, as a pointer
/// would: press, a few small moves, the drop, a release.
fn drag(cx: &mut VisualTestContext, from: &str, to: &str) {
    let (start, end) = (centre(cx, from), centre(cx, to));
    cx.simulate_mouse_move(start, None, Modifiers::default());
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    for along in [0.25_f32, 0.5, 0.75] {
        let at = point(
            start.x + (end.x - start.x) * along,
            start.y + (end.y - start.y) * along,
        );
        cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::default());
        redraw(cx);
    }
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
    redraw(cx);
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    redraw(cx);
}

fn places(fake: &FakeDaemon, cx: &mut VisualTestContext, wanted: usize) -> Vec<Value> {
    wait_until(cx, |_| fake.requests("place_task").len() >= wanted);
    fake.requests("place_task")
}

fn open(
    tasks: Vec<TaskInfo>,
    projects: Vec<ProjectInfo>,
    cx: &mut TestAppContext,
) -> (FakeDaemon, gpui::Entity<AppState>) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("place_task" | "pin_task") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let runtime = Box::leak(Box::new(runtime::start().unwrap()));
    let client = fake.client(runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    cx.update(gpui_component::init);
    app.update(cx, |app, cx| {
        app.show_connected();
        app.receive(ListFeed::Connected { client, tasks }, cx);
        app.projects_loaded(projects, cx);
    });
    (fake, app)
}

fn window<'a>(
    app: &gpui::Entity<AppState>,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
        gpui::base::Root::new(view, window, cx)
    });
    redraw(cx);
    cx
}

#[gpui::test]
fn dragging_an_unfiled_task_down_the_list_places_it_below_the_one_it_lands_on(
    cx: &mut TestAppContext,
) {
    let tasks = vec![
        task(1, "Alpha", 30),
        task(2, "Bravo", 20),
        task(3, "Charlie", 10),
    ];
    let (fake, app) = open(tasks, Vec::new(), cx);
    let cx = window(&app, cx);

    drag(cx, "Alpha", "Charlie");

    assert_eq!(
        places(&fake, cx, 1),
        [json!({"type": "place_task", "task": id(1), "next_to": id(3), "below": true})]
    );
}

#[gpui::test]
fn dragging_an_unfiled_task_up_the_list_places_it_above_the_one_it_lands_on(
    cx: &mut TestAppContext,
) {
    let tasks = vec![
        task(1, "Alpha", 30),
        task(2, "Bravo", 20),
        task(3, "Charlie", 10),
    ];
    let (fake, app) = open(tasks, Vec::new(), cx);
    let cx = window(&app, cx);

    drag(cx, "Charlie", "Alpha");

    assert_eq!(
        places(&fake, cx, 1),
        [json!({"type": "place_task", "task": id(3), "next_to": id(1), "below": false})]
    );
}

#[gpui::test]
fn dragging_a_task_inside_a_project_places_it_in_the_projects_list(cx: &mut TestAppContext) {
    let inside = |n, title, place| TaskInfo {
        project: Some(PROJECT.parse().unwrap()),
        ..task(n, title, place)
    };
    let tasks = vec![
        inside(1, "Alpha", 30),
        inside(2, "Bravo", 20),
        task(3, "Loose", 10),
    ];
    let (fake, app) = open(tasks, vec![project()], cx);
    let cx = window(&app, cx);

    drag(cx, "Bravo", "Alpha");

    assert_eq!(
        places(&fake, cx, 1),
        [json!({"type": "place_task", "task": id(2), "next_to": id(1), "below": false})]
    );
}

#[gpui::test]
fn dragging_a_pinned_task_onto_another_pins_it_in_its_place(cx: &mut TestAppContext) {
    let pinned = |n, title, rank| TaskInfo {
        pinned: Some(rank),
        ..task(n, title, 0)
    };
    let tasks = vec![
        pinned(1, "Alpha", 0),
        pinned(2, "Bravo", 1),
        task(3, "Loose", 5),
    ];
    let (fake, app) = open(tasks, Vec::new(), cx);
    let cx = window(&app, cx);

    drag(cx, "Bravo", "Alpha");
    wait_until(cx, |_| !fake.requests("pin_task").is_empty());

    assert_eq!(
        fake.requests("pin_task"),
        [json!({"type": "pin_task", "task": id(2), "before": id(1)})]
    );
}
