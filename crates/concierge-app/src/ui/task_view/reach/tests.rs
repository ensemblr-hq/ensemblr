//! The header's one menu for what the Task can reach: each row opens its
//! choices, and the choice picked there is the one asked for.

use concierge_client::{ClaudeOptions, TaskInfo, TaskState, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    size,
};
use gpui_component::menu::PopupMenu;
use serde_json::{Value, json};

use super::reach_menu;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::task::{TaskFeed, TaskModel};

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

fn info() -> TaskInfo {
    TaskInfo {
        id: TASK.parse::<TaskId>().unwrap(),
        title: Some("Notes".to_owned()),
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
    }
}

/// How wide the window is where the menu sits at its right edge.
const WINDOW_WIDTH: f32 = 800.;

/// The room the menu leaves at the window's right edge, as the header's
/// Connectors button beside the Access button does.
const RIGHT_GAP: f32 = 40.;

/// Shows the menu as a window's whole content, so keys reach it: at its
/// left edge, or at its right where the header's button puts it.
struct Host {
    menu: Entity<PopupMenu>,
    at_right_edge: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_start()
            .when(self.at_right_edge, |row| {
                row.justify_end().pr(px(RIGHT_GAP))
            })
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

/// The menu over an attached Task, the daemon answering every change, and
/// what keeps the daemon running.
fn open_menu(
    cx: &mut TestAppContext,
    at_right_edge: bool,
) -> (FakeDaemon, &mut VisualTestContext, tokio::runtime::Runtime) {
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
                    task: info(),
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: Vec::new(),
                    options: ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                }),
            },
            cx,
        );
    });
    let (_host, cx) = cx.add_window_view(|window, cx| {
        let menu = PopupMenu::build(window, cx, |menu, window, cx| {
            reach_menu(menu, &task, window, cx)
        });
        let focus = menu.focus_handle(cx);
        window.focus(&focus, cx);
        Host {
            menu,
            at_right_edge,
        }
    });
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
        let (fake, cx, _runtime) = open_menu(cx, false);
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

#[gpui::test]
fn at_the_windows_right_edge_a_submenu_opens_on_the_left(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_fake, cx, _runtime) = open_menu(cx, true);
    cx.simulate_resize(size(px(WINDOW_WIDTH), px(600.)));
    draw(cx);

    // The first row, Access level: its submenu shows while it is selected.
    cx.simulate_keystrokes("down");
    draw(cx);

    let menu = cx.debug_bounds("reach-menu").unwrap();
    let level = cx
        .debug_bounds("choice-Sandboxed")
        .expect("the Access levels show");
    // On the menu's left, where there is room, rather than past the
    // window's edge on its right. The test window pulls a submenu that
    // runs past it back in; the app's didn't, and cut it off.
    assert!(level.right() <= menu.left(), "{menu:?} {level:?}");
    assert!(level.left() >= px(0.), "{level:?}");
}
