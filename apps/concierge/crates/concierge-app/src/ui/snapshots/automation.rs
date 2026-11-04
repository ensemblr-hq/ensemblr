//! The New Automation screen in the Main window: just opened on its Prompt
//! with the keyboard in its name, filled in and on its Settings tab with a
//! schedule it reads back in words, and after Save with the fields it
//! found wrong marked and their tabs' dots red.

use std::fs;
use std::path::Path;

use concierge_client::{GrantAvailability, GrantStatus};
use concierge_core::{AccessLevel, ApprovalMode, Grant};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{automations, headless_app, project_id, projects};
use crate::model::automations::form::Field;
use crate::model::automations::tabs::AutomationTab;
use crate::state::automation::AutomationModel;
use crate::ui::main_window::MainWindow;

/// What the form shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Just opened.
    Empty,
    /// Every field filled in, a weekday schedule among them.
    Filled,
    /// Saved with no name, no prompt and a schedule of four parts.
    Invalid,
}

/// As tall as the Main window's other scenes: the tabs keep the screen in
/// view.
const HEIGHT: f32 = 820.;

fn grants() -> Vec<GrantStatus> {
    vec![
        GrantStatus {
            grant: Grant::BrowserControl,
            availability: GrantAvailability::Available,
        },
        GrantStatus {
            grant: Grant::ComputerUse,
            availability: GrantAvailability::Available,
        },
    ]
}

fn fill(scene: Scene, model: &Entity<AutomationModel>, cx: &mut gpui::App) {
    model.update(cx, |model, cx| match scene {
        Scene::Empty => {}
        Scene::Filled => {
            model.edit(
                |draft| {
                    "Weekday plan".clone_into(&mut draft.name);
                    "Read yesterday's notes in the Folder and write three lines \
                                    on what is due today."
                        .clone_into(&mut draft.prompt);
                    "30 8 * * 1-5".clone_into(&mut draft.schedule);
                    draft.project = Some(project_id(1));
                    draft.folders = vec!["/home/me/Documents/Notes".into()];
                    draft.set_access(AccessLevel::HomeAccess);
                    draft.approval_mode = ApprovalMode::Ask;
                    draft.set_grant(Grant::BrowserControl, true);
                },
                cx,
            );
            model.leave(Field::Name, cx);
        }
        Scene::Invalid => {
            model.edit(|draft| "0 9 * *".clone_into(&mut draft.schedule), cx);
            model.save(cx);
        }
    });
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            app.automations_loaded(automations(), cx);
            app.grants_checked(grants(), cx);
            app.start_new_automation(cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(HEIGHT)), |window, cx| {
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
    cx.update(|cx| {
        let model = main
            .read(cx)
            .automation_view()
            .map(|view| view.read(cx).model().clone())
            .unwrap();
        fill(scene, &model, cx);
    });
    if matches!(scene, Scene::Filled) {
        cx.update_window(window.into(), |_, window, cx| {
            let view = main.read(cx).automation_view().cloned().unwrap();
            view.update(cx, |view, cx| {
                view.show_tab(AutomationTab::Settings, window, cx);
            });
        })
        .unwrap();
    }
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
pub(super) fn render_the_new_automation_screen() {
    let directory = super::directory();
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Empty, "automation-new"),
        (Scene::Filled, "automation-new-filled"),
        (Scene::Invalid, "automation-new-invalid"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
