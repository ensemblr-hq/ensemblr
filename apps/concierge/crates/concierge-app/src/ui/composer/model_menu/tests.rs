//! The model menu: a long list of models stays inside the window with its
//! rows evenly tall, and the level submenu's row picked is the model and
//! level asked for.

use concierge_client::{ClaudeOptions, ModelOption, TaskInfo, TaskState, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, Harness, TaskId, ThinkingLevel};
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    size,
};
use gpui_component::menu::PopupMenu;
use serde_json::json;

use super::{level_menu, model_menu};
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

/// One of the many models a Harness such as Pi offers, without levels.
fn numbered(index: usize) -> ModelOption {
    ModelOption {
        value: format!("model-{index}"),
        display_name: format!("Model {index}"),
        description: String::new(),
        thinking_levels: None,
        is_default: false,
        default_level: None,
    }
}

/// Like [`numbered`], with thinking levels, so its row opens a submenu.
fn levelled(index: usize) -> ModelOption {
    ModelOption {
        thinking_levels: Some(vec![ThinkingLevel::High]),
        ..numbered(index)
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

/// A Composer over a Task attached with `models`, the daemon answering
/// model and level changes, and what keeps the daemon running.
fn composer(
    models: Vec<ModelOption>,
    cx: &mut TestAppContext,
) -> (FakeDaemon, Entity<ComposerState>, tokio::runtime::Runtime) {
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
                        models,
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
    let state = cx.new(|cx| ComposerState::new(task, cx));
    (fake, state, runtime)
}

/// Shows the menu at the window's top left, focused so keys reach it.
struct Host(Entity<PopupMenu>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().flex().items_start().child(
            div()
                .debug_selector(|| "model-menu".to_owned())
                .child(self.0.clone()),
        )
    }
}

/// `state`'s model menu, drawn in a window 600 px tall.
fn drawn_menu<'a>(
    state: &Entity<ComposerState>,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    let state = state.clone();
    let (_host, cx) = cx.add_window_view(|window, cx| {
        let menu = PopupMenu::build(window, cx, |menu, window, cx| {
            model_menu(menu, &state, window, cx)
        });
        Host(menu)
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    cx
}

#[gpui::test]
fn a_list_of_models_taller_than_the_window_scrolls_inside_it(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let models: Vec<ModelOption> = (1..=60).map(numbered).collect();
    let (_fake, state, _runtime) = composer(models, cx);
    let cx = drawn_menu(&state, cx);

    let menu = cx.debug_bounds("model-menu").unwrap();

    // Sixty rows run far past the window; the menu stops at half of it.
    assert!(menu.size.height <= px(300.), "{menu:?}");
}

#[gpui::test]
fn a_scrolling_list_keeps_rows_without_levels_as_tall_as_rows_with_them(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    // Model 3 opens a submenu; sixty rows make the menu scroll.
    let models = (1..=60)
        .map(|index| {
            if index == 3 {
                levelled(index)
            } else {
                numbered(index)
            }
        })
        .collect();
    let (_fake, state, _runtime) = composer(models, cx);
    let cx = drawn_menu(&state, cx);

    let top = |cx: &mut VisualTestContext, row| cx.debug_bounds(row).unwrap().origin.y;
    let first = top(cx, "model-Model 1");
    let second = top(cx, "model-Model 2");
    let fourth = top(cx, "model-Model 4");

    // Model 3's submenu row, between the second and the fourth, is as
    // tall as the first.
    assert_eq!(
        fourth - second,
        (second - first) * 2.,
        "{first:?} {second:?} {fourth:?}"
    );
}

#[gpui::test]
fn picking_a_level_row_asks_for_that_rows_model_and_level(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (fake, state, _runtime) = composer(vec![opus()], cx);
    let task = state.read_with(cx, |state, _| state.task().clone());
    let (_host, cx) = cx.add_window_view(|window, cx| {
        let menu = PopupMenu::build(window, cx, |menu, window, cx| {
            level_menu(menu, &opus(), Harness::ClaudeCode, None, &state, window, cx)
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
