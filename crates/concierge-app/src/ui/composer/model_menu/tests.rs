//! The level submenu: the row picked is the model and level asked for.

use concierge_client::{ClaudeOptions, ModelOption, TaskInfo, TaskState, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, Harness, TaskId, ThinkingLevel};
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, Render, TestAppContext, Window,
};
use gpui_component::menu::PopupMenu;
use serde_json::json;

use super::level_menu;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::composer::ComposerState;
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::task::{TaskFeed, TaskModel};

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

fn opus() -> ModelOption {
    ModelOption {
        value: "opus".to_owned(),
        display_name: "Opus".to_owned(),
        // No note above the rows, so the first row is the first item.
        description: String::new(),
        thinking_levels: Some(vec![
            ThinkingLevel::Low,
            ThinkingLevel::High,
            ThinkingLevel::Max,
        ]),
        is_default: false,
        default_level: None,
    }
}

fn info() -> TaskInfo {
    TaskInfo {
        id: TASK.parse::<TaskId>().unwrap(),
        title: Some("Notes".to_owned()),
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
        harness: Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
    }
}

/// Shows the menu as a window's whole content, so keys reach it.
struct Host(Entity<PopupMenu>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.0.clone()
    }
}

#[gpui::test]
fn picking_a_level_row_asks_for_that_rows_model_and_level(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_model" | "set_thinking_level") => done(),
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
                    options: ClaudeOptions {
                        models: vec![opus()],
                        commands: Vec::new(),
                    },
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
    let state = cx.new(|cx| ComposerState::new(task.clone(), cx));
    let (_host, cx) = cx.add_window_view(|window, cx| {
        let menu = PopupMenu::build(window, cx, |menu, _, _| {
            level_menu(menu, &opus(), Harness::ClaudeCode, None, &state)
        });
        let focus = menu.focus_handle(cx);
        window.focus(&focus, cx);
        Host(menu)
    });
    cx.run_until_parked();

    // Claude Code's default, Low, then High.
    cx.simulate_keystrokes("down down down enter");
    wait_until(cx, |cx| {
        let asked = !fake.requests("set_thinking_level").is_empty();
        asked && task.read_with(cx, |task, _| !task.is_changing_model())
    });

    assert_eq!(
        fake.requests("set_model"),
        [json!({"type": "set_model", "task": TASK, "model": "opus"})]
    );
    assert_eq!(
        fake.requests("set_thinking_level"),
        [json!({"type": "set_thinking_level", "task": TASK, "level": "high"})]
    );
}
