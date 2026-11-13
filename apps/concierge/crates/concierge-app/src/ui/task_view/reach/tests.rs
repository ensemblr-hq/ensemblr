//! The header's one menu for what the Task can reach: each row opens its
//! choices, and the choice picked there is the one asked for.

use concierge_client::{ClaudeOptions, TaskInfo, TaskState, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId};
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    size,
};
use gpui_component::WindowExt;
use gpui_component::menu::PopupMenu;
use serde_json::{Value, json};

use super::{ROWS_WIDTH, reach_menu};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::access::SUBMENU_WIDTH;

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

fn info(grants: &[Grant]) -> TaskInfo {
    TaskInfo {
        id: TASK.parse::<TaskId>().unwrap(),
        title: Some("Notes".to_owned()),
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: grants.to_vec(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

/// How wide the window is: room for a submenu on either side of the menu.
const WINDOW_WIDTH: f32 = 1000.;

/// Shows the menu as a window's whole content, so keys reach it, its left
/// edge `left` from the window's.
struct Host {
    menu: Entity<PopupMenu>,
    left: f32,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_start()
            .pl(px(self.left))
            .child(
                div()
                    .debug_selector(|| "reach-menu".to_owned())
                    .child(self.menu.clone()),
            )
    }
}

/// Draws the window twice: the menu places its submenus from where it was
/// drawn last.
fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }
}

/// The kinds of request the menu's choices make.
const CHANGES: [&str; 3] = ["set_access_level", "set_approval_mode", "set_grant"];

/// An attached Task, the daemon answering every change, and what keeps the
/// daemon running.
fn attached_task(
    cx: &mut TestAppContext,
    grants: &[Grant],
) -> (FakeDaemon, Entity<TaskModel>, tokio::runtime::Runtime) {
    let fake = FakeDaemon::start(|request: &Value| match request["type"].as_str() {
        Some(kind) if CHANGES.contains(&kind) => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let task = cx.new(|cx| TaskModel::new(TASK.parse().unwrap(), app, cx));
    task.update(cx, |task, cx| {
        task.receive(
            TaskFeed::Attached {
                history: Vec::new(),
                state: Box::new(TaskState {
                    task: info(grants),
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
    (fake, task, runtime)
}

/// The menu over `task`, focused so keys reach it.
fn host(
    task: &Entity<TaskModel>,
    left: f32,
    window: &mut Window,
    cx: &mut Context<'_, Host>,
) -> Host {
    let menu = PopupMenu::build(window, cx, |menu, window, cx| {
        reach_menu(menu, task, window, cx)
    });
    let focus = menu.focus_handle(cx);
    window.focus(&focus, cx);
    Host { menu, left }
}

/// The menu over an attached Task, the daemon answering every change, and
/// what keeps the daemon running.
fn open_menu<'a>(
    cx: &'a mut TestAppContext,
    left: f32,
    grants: &[Grant],
) -> (
    FakeDaemon,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    let (fake, task, runtime) = attached_task(cx, grants);
    let (_host, cx) = cx.add_window_view(|window, cx| host(&task, left, window, cx));
    cx.run_until_parked();
    (fake, cx, runtime)
}

#[gpui::test]
fn each_row_opens_its_choices_and_the_one_picked_is_asked_for(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let cases = [
        // The first row, Access level; its submenu opens on Sandboxed.
        (
            "down right enter",
            json!({"type": "set_access_level", "task": TASK, "access": "sandboxed"}),
        ),
        // The second row, Approval mode; its submenu opens on Ask, then Auto.
        (
            "down down right down enter",
            json!({"type": "set_approval_mode", "task": TASK, "approval_mode": "auto"}),
        ),
    ];
    for (keys, wanted) in cases {
        let (fake, cx, _runtime) = open_menu(cx, 0., &[]);
        let asked = |fake: &FakeDaemon| -> Vec<Value> {
            CHANGES
                .iter()
                .flat_map(|kind| fake.requests(kind))
                .collect()
        };

        cx.simulate_keystrokes(keys);
        wait_until(cx, |_| !asked(&fake).is_empty());

        assert_eq!(asked(&fake), [wanted], "{keys}");
    }
}

/// Opens the Access level row of a menu whose left edge is `left` from the
/// window's, and returns where the menu and its first choice were
/// drawn.
fn access_levels_at(
    left: f32,
    cx: &mut TestAppContext,
) -> (gpui::Bounds<gpui::Pixels>, gpui::Bounds<gpui::Pixels>) {
    let (_fake, cx, _runtime) = open_menu(cx, left, &[]);
    cx.simulate_resize(size(px(WINDOW_WIDTH), px(600.)));
    draw(cx);
    // The first row, Access level: its submenu shows while it is selected.
    cx.simulate_keystrokes("down");
    draw(cx);
    (
        cx.debug_bounds("reach-menu").unwrap(),
        cx.debug_bounds("choice-Sandboxed")
            .expect("the Access levels show"),
    )
}

#[gpui::test]
fn a_submenu_opens_on_the_right_when_it_fits_there_and_on_the_left_when_not(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_component::init);

    // gpui-component opens a submenu on the left when, set at the menu's
    // right edge, it would run past the window: by the menu's own width
    // until the submenu was drawn, by the submenu's after
    // (`update_submenu_menu_anchor` in `popup_menu.rs`). Clear of both,
    // it opens on the right, then on the left.
    let (menu, level) = access_levels_at(WINDOW_WIDTH - ROWS_WIDTH - SUBMENU_WIDTH - 30., cx);
    assert!(level.left() >= menu.right(), "{menu:?} {level:?}");
    assert!(level.right() <= px(WINDOW_WIDTH), "{level:?}");

    let (menu, level) = access_levels_at(WINDOW_WIDTH - 2. * ROWS_WIDTH + 10., cx);
    assert!(level.right() <= menu.left(), "{menu:?} {level:?}");
    assert!(level.left() >= px(0.), "{level:?}");
}

#[gpui::test]
fn with_both_grants_on_every_row_still_fits_the_menu(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_fake, cx, _runtime) = open_menu(cx, 0., &[Grant::BrowserControl, Grant::ComputerUse]);
    draw(cx);

    let menu = cx.debug_bounds("reach-menu").unwrap();

    assert_eq!(menu.size.width, px(ROWS_WIDTH), "{menu:?}");
}

/// The same menu in a window with a `Root`, which a dialog needs.
fn open_rooted_menu(
    cx: &mut TestAppContext,
) -> (FakeDaemon, &mut VisualTestContext, tokio::runtime::Runtime) {
    let (fake, task, runtime) = attached_task(cx, &[]);
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|cx| host(&task, 0., window, cx));
        gpui::base::Root::new(host, window, cx)
    });
    cx.run_until_parked();
    (fake, cx, runtime)
}

/// The Approval mode submenu's choices, with the keys that pick the last.
const NEVER_ASK_KEYS: &str = "down down right down down enter";

#[gpui::test]
fn the_approval_mode_menu_offers_never_ask_and_asks_before_it_is_set(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (fake, cx, _runtime) = open_rooted_menu(cx);

    cx.simulate_keystrokes(NEVER_ASK_KEYS);
    cx.run_until_parked();

    // Nothing is asked of the daemon until the user says yes.
    assert_eq!(fake.requests("set_approval_mode").len(), 0);
    assert!(cx.update(WindowExt::has_active_dialog));

    cx.simulate_keystrokes("enter");
    wait_until(cx, |_| !fake.requests("set_approval_mode").is_empty());
    assert_eq!(
        fake.requests("set_approval_mode"),
        [json!({"type": "set_approval_mode", "task": TASK, "approval_mode": "never_ask"})]
    );
}

#[gpui::test]
fn cancelling_the_never_ask_question_leaves_the_mode_as_it_was(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (fake, cx, _runtime) = open_rooted_menu(cx);

    cx.simulate_keystrokes(NEVER_ASK_KEYS);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    assert!(!cx.update(WindowExt::has_active_dialog));
    assert_eq!(fake.requests("set_approval_mode").len(), 0);
}
