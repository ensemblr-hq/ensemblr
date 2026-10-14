//! The header's one menu for what the Task can reach: each row opens its
//! choices, and the choice picked there is the one asked for.

use concierge_client::{ClaudeOptions, TaskInfo, TaskState, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, Render, TestAppContext,
    VisualTestContext, Window,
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

/// Shows the menu as a window's whole content, so keys reach it.
struct Host(Entity<PopupMenu>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.0.clone()
    }
}

/// The kinds of request the menu's choices make.
const CHANGES: [&str; 3] = ["set_access_level", "set_approval_mode", "set_grant"];

/// The menu over an attached Task, the daemon answering every change, and
/// what keeps the daemon running.
fn open_menu(
    cx: &mut TestAppContext,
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
        Host(menu)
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
        let (fake, cx, _runtime) = open_menu(cx);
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
