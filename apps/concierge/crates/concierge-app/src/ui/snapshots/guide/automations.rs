//! The Automation editor's Triggers, schedule menus and Machines, and what an
//! Automation's sidebar row opens.

use std::path::Path;

use concierge_client::{AccountMachine, AccountThing, AutomationInfo, RunMachinesSpec};
use concierge_core::MachineId;
use gpui_component::ThemeMode;

use super::{open, scroll};
use crate::model::automations::tabs::AutomationTab;
use crate::model::placement::MovedKind;
use crate::ui::placement::open_move;
use crate::ui::snapshots::surfaces::Opened;
use crate::ui::snapshots::{accounts, automation_id, automations, render_scenes, task_id};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    Hour,
    Minute,
    Advanced,
    CronOnly,
    Watched,
    LoginOrWake,
    Terminal,
    Machines,
    MoveToProject,
    Rename,
    MoveToAccount,
    SaveChanges,
}

/// The id of the fixture Machine ending in `n`.
fn machine_id(n: u8) -> MachineId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000004{n:02}")
        .parse()
        .unwrap()
}

/// The Automations, the Weekly receipts one set to run on this Machine and on
/// one that has since signed out.
fn on_two_machines() -> Vec<AutomationInfo> {
    let mut listed = automations();
    listed[0].spec.machines = Some(RunMachinesSpec::Only {
        machines: vec![machine_id(1), machine_id(3)],
    });
    listed
}

/// Opens Automation `n` on its Settings tab in `mode`'s theme.
fn settings_tab(mode: ThemeMode, n: u8) -> Opened {
    open(mode, |app, cx| {
        app.show_automation_tab(automation_id(n), AutomationTab::Settings, cx);
        app.select_automation(automation_id(n), cx);
    })
}

/// Gives the open editor the Account's two signed-in Machines.
fn show_machines(opened: &mut Opened) {
    let machines = [(1, "studio", true), (2, "ada-laptop", false)]
        .map(|(n, name, this)| AccountMachine {
            id: machine_id(n),
            name: name.to_owned(),
            this,
            signed_in: 0,
            last_seen: 0,
        })
        .to_vec();
    opened.in_window(|main, _, cx| {
        let view = main.read(cx).automation_view().cloned().unwrap();
        let model = view.read(cx).model().clone();
        model.update(cx, |model, cx| model.show_machines(machines, cx));
    });
}

/// Changes the open editor's schedule to `cron`, or its name when `cron` is
/// `None`, without saving.
fn edit(opened: &mut Opened, cron: Option<&str>) {
    opened.in_window(|main, _, cx| {
        let view = main.read(cx).automation_view().cloned().unwrap();
        let model = view.read(cx).model().clone();
        model.update(cx, |model, cx| {
            model.edit(
                |draft| match cron {
                    Some(cron) => cron.clone_into(&mut draft.schedule),
                    None => draft.name.push_str(" and bills"),
                },
                cx,
            );
        });
    });
}

/// The window of a `scene` that works in the editor, in `mode`'s theme.
fn editor(scene: Scene, mode: ThemeMode) -> Opened {
    match scene {
        Scene::Watched => settings_tab(mode, 2),
        Scene::LoginOrWake => settings_tab(mode, 4),
        Scene::Terminal => settings_tab(mode, 5),
        Scene::Machines => {
            let mut opened = settings_tab(mode, 1);
            let app = opened.app.clone();
            opened.cx.update(|cx| {
                app.update(cx, |app, cx| {
                    app.automations_loaded(on_two_machines(), cx);
                });
            });
            show_machines(&mut opened);
            scroll(&mut opened, (900., 600.), 230.);
            opened
        }
        _ => {
            let mut opened = settings_tab(mode, 1);
            match scene {
                Scene::Hour => opened.click(HOUR_BUTTON.0, HOUR_BUTTON.1),
                Scene::Minute => opened.click(MINUTE_BUTTON.0, MINUTE_BUTTON.1),
                Scene::Advanced => opened.click(ADVANCED_BUTTON.0, ADVANCED_BUTTON.1),
                Scene::CronOnly => edit(&mut opened, Some("*/15 * * * *")),
                _ => {
                    edit(&mut opened, None);
                    let app = opened.app.clone();
                    opened
                        .cx
                        .update(|cx| app.update(cx, |app, cx| app.select(Some(task_id(2)), cx)));
                    opened.redraw();
                }
            }
            opened
        }
    }
}

/// Where the schedule's hour, minute and Advanced buttons sit.
const HOUR_BUTTON: (f32, f32) = (651., 306.);
const MINUTE_BUTTON: (f32, f32) = (714., 306.);
const ADVANCED_BUTTON: (f32, f32) = (356., 343.);

/// The window of a `scene` that works from the sidebar, in `mode`'s theme. The
/// digest moves out of the work Account, where [`accounts::sign_in_to_both`]
/// puts it.
fn sidebar(scene: Scene, mode: ThemeMode) -> Opened {
    let mut opened = open(mode, |app, cx| {
        if matches!(scene, Scene::MoveToAccount) {
            accounts::sign_in_to_both(app, cx);
        }
        app.select(Some(task_id(2)), cx);
    });
    match scene {
        Scene::MoveToProject => {
            opened.right_click(230., 507.);
            opened.hover(300., 585.);
        }
        Scene::Rename => opened.in_window(|main, window, cx| {
            main.update(cx, |main, cx| {
                main.start_renaming_automation(automation_id(1), window, cx);
            });
        }),
        _ => {
            let app = opened.app.clone();
            opened.in_window(|_, window, cx| {
                open_move(
                    app,
                    AccountThing::Automation {
                        id: automation_id(3),
                    },
                    MovedKind::Automation,
                    "Standup digest",
                    accounts::work(),
                    window,
                    cx,
                );
            });
        }
    }
    opened
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let opened = match scene {
        Scene::MoveToProject | Scene::Rename | Scene::MoveToAccount => sidebar(scene, mode),
        _ => editor(scene, mode),
    };
    opened.save(path);
}

/// Renders the Automation scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_guide_automations() {
    render_scenes(
        &[
            (Scene::Hour, "guide-automation-hour-menu"),
            (Scene::Minute, "guide-automation-minute-menu"),
            (Scene::Advanced, "guide-automation-advanced-cron"),
            (Scene::CronOnly, "guide-automation-cron-only"),
            (Scene::Watched, "guide-automation-watched-folder"),
            (Scene::LoginOrWake, "guide-automation-login-or-wake"),
            (Scene::Terminal, "guide-automation-terminal-command"),
            (Scene::Machines, "guide-automation-machines"),
            (Scene::MoveToProject, "guide-automation-move-to-project"),
            (Scene::Rename, "guide-automation-rename"),
            (Scene::MoveToAccount, "guide-automation-move-to-account"),
            (Scene::SaveChanges, "guide-automation-save-changes"),
        ],
        render,
    );
}
