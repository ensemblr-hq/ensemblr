//! The open Task in narrow windows: its header stays one row and cuts its
//! buttons off at the edge of a strip that scrolls, beside the Outputs and
//! with them hidden, and the waiting permission request puts Deny and
//! Allow under its heading; and a new Task's Composer with the Harness and
//! Account chips at the least width.

use std::fs;
use std::path::Path;

use concierge_client::{TaskInfo, TaskListEvent, Update};
use concierge_core::{ConnectorSetting, Harness};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::connectors::scoped;
use super::{automations, headless_app, projects, show_the_open_task, task_id, tasks};
use crate::state::app::ListFeed;
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

/// The main window's least width, as `app.rs` opens it.
const LEAST_WIDTH: f32 = 760.;

/// How the window is drawn.
#[derive(Clone, Copy)]
struct Scene {
    width: f32,
    outputs_hidden: bool,
    /// A new Task on a Machine with two Accounts and two Harnesses: the
    /// Harness and Account chips wrap in the Composer.
    chips: bool,
}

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
    if scene.chips {
        cx.update(|cx| {
            let model = main.read(cx).task_view().unwrap().read(cx).model().clone();
            let task = TaskInfo {
                can_change_harness: true,
                can_change_account: true,
                account: super::accounts::work(),
                ..tasks().remove(0)
            };
            model.update(cx, |model, cx| {
                model.receive(TaskFeed::Update(Update::TaskChanged { task }), cx);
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

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_task_in_narrow_windows() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (
            Scene {
                width: 960.,
                outputs_hidden: false,
                chips: false,
            },
            "narrow",
        ),
        (
            Scene {
                width: LEAST_WIDTH,
                outputs_hidden: false,
                chips: false,
            },
            "narrowest",
        ),
        (
            Scene {
                width: LEAST_WIDTH,
                outputs_hidden: true,
                chips: false,
            },
            "narrowest-no-outputs",
        ),
        (
            Scene {
                width: LEAST_WIDTH,
                outputs_hidden: false,
                chips: true,
            },
            "narrowest-account-chips",
        ),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
