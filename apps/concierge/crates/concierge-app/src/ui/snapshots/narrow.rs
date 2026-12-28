//! The open Task in narrow windows: its header stays one row and cuts its
//! buttons off at the edge of a strip that scrolls, beside the Outputs and
//! with them hidden, and the waiting permission request puts Deny and
//! Allow under its heading; and a new Task's Composer with the Harness and
//! Account chips at the least width; and a long prompt, its bubble kept
//! inside the column, at the least width with the sidebar open and closed,
//! at 1280 and at 2560.

use super::open_main_window;
use std::path::Path;

use ensemblr_lang::Language;

use concierge_client::{Author, EntryKind, TaskInfo, TaskListEvent, TaskStatus, Update};
use concierge_core::{ConnectorSetting, Harness};
use gpui::{Entity, HeadlessAppContext, px, size};
use gpui_component::ThemeMode;

use super::automation_fixtures::runs;
use super::connectors::scoped;
use super::{
    automation_id, automations, entry, headless_app, projects, show_the_open_task, task_id,
    task_state, tasks,
};
use crate::model::automations::tabs::AutomationTab;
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
    /// The notice for an AppImage that couldn't install itself, its reason
    /// long.
    install_failed: bool,
    /// A Folder was dropped on the composer, which says why it can't go.
    folder_refused: bool,
}

impl Scene {
    /// The plain window `width` wide, with every switch off.
    const fn at(width: f32) -> Self {
        Self {
            width,
            outputs_hidden: false,
            chips: false,
            long: false,
            open_sidebar: false,
            install_failed: false,
            folder_refused: false,
        }
    }
}

/// A prompt long enough to wrap over several lines in any window.
const LONG_PROMPT: &str = "Now make one combined list of every field both the March and \
    April invoice templates ask for, with types and options baked in, so I can hand it to an \
    agent to build the form in the app. We won't connect that form to the accounting system \
    yet, we just need to build it.";

/// Why an install failed, long enough to wrap the notice at any width.
const LONG_REASON: &str = "Couldn't write /home/ada/.config/systemd/user/\
    concierge-daemon.service: Read-only file system (os error 30)";

/// Writes `scene`'s window in `mode`'s theme to `path`. A Task outside a
/// Project and before its first message, with no history and nothing waiting,
/// is the one place its Account can change.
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
            if scene.install_failed {
                app.report(crate::app::install_notice(LONG_REASON), cx);
            }
            if scene.outputs_hidden {
                app.toggle_outputs(task_id(1), cx);
            }
        });
    });
    let (main, window) = open_main_window(&mut cx, &app, size(px(scene.width), px(640.)), mode);
    show_the_open_task(&main, &mut cx);
    if scene.folder_refused {
        refuse_a_folder(&main, &mut cx);
    }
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
            let report = scoped(&[("plugin:office:mailspring", ConnectorSetting::Off)], None);
            model.loaded_report(report, cx);
        });
    });
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// Drops a folder on the composer of `main`'s Task through `cx`, so that the
/// composer says why it can't go with a message.
fn refuse_a_folder(main: &Entity<MainWindow>, cx: &mut HeadlessAppContext) {
    let folder = super::fixture_dir("Invoices/2026-03");
    cx.update(|cx| {
        let task = main.read(cx).task_view().unwrap().read(cx);
        let state = task.composer().read(cx).state().clone();
        state.update(cx, |state, cx| state.add_attachments(vec![folder], cx));
    });
    cx.run_until_parked();
}

/// Writes the Run history of the first fixture Automation, with a Run in
/// most states and one long title, to `path`: in a window `width` wide, in
/// `language` and `mode`'s theme.
fn render_run_history((width, language): (f32, Language), mode: ThemeMode, path: &Path) {
    let _restore = ensemblr_lang::serial();
    ensemblr_lang::set(language);
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.show_connected();
            let mut listed = tasks();
            for task in &mut listed {
                if task.id == task_id(2) {
                    task.title = Some(LONG_PROMPT.to_owned());
                }
            }
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(listed)), cx);
            app.projects_loaded(projects(), cx);
            app.automations_loaded(automations(), cx);
            app.runs_loaded(automation_id(1), runs(1), cx);
            app.show_automation_tab(automation_id(1), AutomationTab::Runs, cx);
            app.select_automation(automation_id(1), cx);
        });
    });
    let (main, window) = open_main_window(&mut cx, &app, size(px(width), px(640.)), mode);
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// Renders every scene of the narrow windows and of the Run history into
/// `target/ui-snapshots`, in both themes.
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
            (
                Scene {
                    install_failed: true,
                    ..Scene::at(LEAST_WIDTH)
                },
                "narrowest-install-failed",
            ),
            (
                Scene {
                    install_failed: true,
                    ..Scene::at(960.)
                },
                "narrow-install-failed",
            ),
            (
                Scene {
                    folder_refused: true,
                    ..Scene::at(LEAST_WIDTH)
                },
                "narrowest-folder-refused",
            ),
        ],
        render,
    );
    super::render_scenes(
        &[
            ((960., Language::English), "narrow-run-history"),
            ((LEAST_WIDTH, Language::English), "narrowest-run-history"),
            ((LEAST_WIDTH, Language::Russian), "narrowest-run-history-ru"),
        ],
        render_run_history,
    );
}
