//! The open Task in narrow windows: its header stays one row and cuts its
//! buttons off at the edge of a strip that scrolls, beside the Outputs and
//! with them hidden, and the waiting permission request puts Deny and
//! Allow under its heading; and a new Task's Composer with the Harness and
//! Account chips at the least width; and a long prompt, its bubble kept
//! inside the column, at the least width with the sidebar open and closed,
//! at 1280 and at 2560.

use std::path::Path;

use concierge_client::{Author, EntryKind, TaskInfo, TaskListEvent, TaskStatus, Update};
use concierge_core::{ConnectorSetting, Harness};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::connectors::scoped;
use super::{
    automations, entry, headless_app, projects, show_the_open_task, task_id, task_state, tasks,
};
use crate::state::app::{AppState, ListFeed};
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

/// The main window's least width, as `app.rs` opens it.
const LEAST_WIDTH: f32 = crate::app::MIN_SIZE.0;

/// How the window is drawn.
#[derive(Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch a scene turns on alone"
)]
struct Scene {
    width: f32,
    outputs_hidden: bool,
    /// A new Task on a Machine with two Accounts and two Harnesses: the
    /// Harness and Account chips wrap in the Composer.
    chips: bool,
    /// The user's last message is a long one.
    long: bool,
    /// The sidebar a narrow window folds is opened over it.
    open_sidebar: bool,
}

impl Scene {
    const fn at(width: f32) -> Self {
        Self {
            width,
            outputs_hidden: false,
            chips: false,
            long: false,
            open_sidebar: false,
        }
    }
}

/// A prompt long enough to wrap over several lines in any window.
const LONG_PROMPT: &str = "Now make one combined list of every field both the March and \
    April invoice templates ask for, with types and options baked in, so I can hand it to an \
    agent to build the form in the app. We won't connect that form to the accounting system \
    yet, we just need to build it.";

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
            app.projects_loaded(projects(), cx);
            app.automations_loaded(automations(), cx);
            if scene.chips {
                app.take_in_accounts(&super::accounts::entries(), cx);
                app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
            }
            app.select(Some(task_id(1)), cx);
            if scene.outputs_hidden {
                app.toggle_outputs(task_id(1), cx);
            }
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(scene.width), px(640.)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    show_the_open_task(&main, &mut cx);
    if scene.open_sidebar {
        cx.update(|cx| app.update(cx, AppState::toggle_sidebar));
    }
    if scene.long {
        cx.update(|cx| {
            let model = main.read(cx).task_view().unwrap().read(cx).model().clone();
            let message = EntryKind::Message {
                author: Author::User,
                text: LONG_PROMPT.to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            };
            model.update(cx, |model, cx| {
                let entry = entry(20, message);
                model.receive(TaskFeed::Update(Update::Entry { entry }), cx);
            });
        });
    }
    if scene.chips {
        cx.update(|cx| {
            let model = main.read(cx).task_view().unwrap().read(cx).model().clone();
            // Outside a Project and before its first message, the one place
            // a Task's Account can change: no history, nothing waiting.
            let task = TaskInfo {
                project: None,
                status: TaskStatus::Idle,
                can_change_harness: true,
                can_change_account: true,
                account: super::accounts::work(),
                ..tasks().remove(0)
            };
            model.update(cx, |model, cx| {
                model.receive(
                    TaskFeed::Attached {
                        history: Vec::new(),
                        state: Box::new(task_state(task)),
                    },
                    cx,
                );
            });
        });
    }
    cx.update(|cx| {
        let view = main.read(cx).task_view().cloned().unwrap();
        let model = view.read(cx).connectors().clone();
        model.update(cx, |model, cx| {
            let report = scoped(&[("plugin:hm:mailspring", ConnectorSetting::Off)], None);
            model.loaded_report(report, cx);
        });
    });
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_task_in_narrow_windows() {
    let long = |width, open_sidebar| Scene {
        long: true,
        open_sidebar,
        ..Scene::at(width)
    };
    super::render_scenes(
        &[
            (Scene::at(960.), "narrow"),
            (Scene::at(LEAST_WIDTH), "narrowest"),
            (
                Scene {
                    outputs_hidden: true,
                    ..Scene::at(LEAST_WIDTH)
                },
                "narrowest-no-outputs",
            ),
            (
                Scene {
                    chips: true,
                    ..Scene::at(LEAST_WIDTH)
                },
                "narrowest-account-chips",
            ),
            (long(LEAST_WIDTH, true), "narrowest-long-prompt"),
            (long(LEAST_WIDTH, false), "narrowest-long-prompt-no-sidebar"),
            (long(1280., false), "long-prompt-1280"),
            (long(2560., false), "long-prompt-2560"),
        ],
        render,
    );
}
