//! Every context menu and dropdown menu of the Main window that no other
//! scene shows open, each opened by the click or right click a person
//! would make, so it sits where the app anchors it: the sidebar's row
//! menus, its "More ways to start" menu, a Project's `…` and Conflict
//! copies; the Task header's reach picker with its Approval mode submenu,
//! Attach Folder and a Folder chip's mode; the composer's Harness and
//! Account menus; the Project view's actions, Folder mode and Attach
//! Folder; and the Automation view's Project, Add Folder, Folder chip,
//! Access level, Approval mode and Account menus. Settings' pickers are in
//! `surfaces_pickers`.

use std::path::Path;

use concierge_client::TaskInfo;
use gpui_component::ThemeMode;

use super::surfaces::{Opened, open_main, open_main_at, render_each};
use super::{accounts, automation_id, projects, task_id, tasks};
use crate::model::automations::tabs::AutomationTab;
use crate::model::projects::screen::ProjectTab;

/// Which menu the window shows open.
#[derive(Clone, Copy)]
enum Scene {
    TaskRow,
    TaskRowMove,
    ProjectRow,
    ProjectActions,
    AutomationRow,
    Start,
    Conflicts,
    Reach,
    ReachApproval,
    AttachFolder,
    FolderChip,
    Harness,
    Account,
    ProjectViewActions,
    ProjectFolderMode,
    ProjectAttach,
    AutomationProject,
    AutomationAddFolder,
    AutomationFolderChip,
    AutomationAccess,
    AutomationApproval,
    AutomationAccount,
}

/// The sidebar with nothing open, Taxes 2026 with two Conflict copies.
pub(super) fn sidebar(mode: ThemeMode) -> Opened {
    open_main(mode, |app, cx| {
        let mut listed = projects();
        listed[0].conflicts = vec![
            "/home/me/Documents/Invoices/totals (conflict ada-desktop).csv".into(),
            "/home/me/Documents/Invoices/summary (conflict ada-desktop).md".into(),
        ];
        app.projects_loaded(listed, cx);
    })
}

/// The March invoices Task open, its composer before the first message
/// with two Accounts and every Harness to choose from.
pub(super) fn open_task(mode: ThemeMode) -> Opened {
    let mut opened = open_main(mode, |app, cx| {
        app.take_in_accounts(&accounts::entries(), cx);
        app.take_in_harnesses(
            concierge_core::Harness::ALL.to_vec(),
            Some(concierge_core::Harness::ClaudeCode),
            cx,
        );
        app.select(Some(task_id(1)), cx);
    });
    opened.attach(TaskInfo {
        can_change_harness: true,
        can_change_account: true,
        account: accounts::work(),
        ..tasks().remove(0)
    });
    opened
}

/// The Weekly receipts Automation on its Settings tab, `height` tall.
pub(super) fn open_automation(mode: ThemeMode, height: f32) -> Opened {
    open_main_at(mode, height, |app, cx| {
        app.take_in_accounts(&accounts::entries(), cx);
        app.show_automation_tab(automation_id(1), AutomationTab::Settings, cx);
        app.select_automation(automation_id(1), cx);
    })
}

fn sidebar_scene(scene: Scene, mode: ThemeMode) -> Opened {
    let mut opened = sidebar(mode);
    match scene {
        Scene::TaskRow => opened.right_click(230., 421.),
        Scene::TaskRowMove => {
            opened.right_click(230., 421.);
            opened.hover(300., 537.);
        }
        Scene::ProjectRow => opened.right_click(230., 251.),
        Scene::ProjectActions => {
            opened.hover(90., 251.);
            opened.click(225., 251.);
        }
        Scene::AutomationRow => opened.right_click(230., 507.),
        Scene::Start => opened.click(227., 54.),
        _ => {
            opened.hover(90., 251.);
            opened.click(158., 251.);
        }
    }
    opened
}

fn task_scene(scene: Scene, mode: ThemeMode) -> Opened {
    let mut opened = open_task(mode);
    match scene {
        Scene::Reach => opened.click(501., 58.),
        Scene::ReachApproval => {
            opened.click(501., 58.);
            opened.hover(501., 121.);
        }
        // At 1280 px the header folds the chips, Open and Add Folder into
        // the one Folders menu, which both scenes open.
        Scene::AttachFolder | Scene::FolderChip => opened.click(333., 58.),
        Scene::Harness => opened.click(460., 774.),
        _ => opened.click(566., 774.),
    }
    opened
}

fn project_scene(scene: Scene, mode: ThemeMode) -> Opened {
    let mut opened = super::project::open(ProjectTab::Folders, mode);
    opened.redraw();
    match scene {
        Scene::ProjectViewActions => opened.click(975., 59.),
        Scene::ProjectFolderMode => opened.click(858., 237.),
        _ => opened.click(335., 294.),
    }
    opened
}

/// A new Automation on its Settings tab, with two Accounts to put it in.
fn open_new_automation(mode: ThemeMode) -> Opened {
    let mut opened = open_main(mode, |app, cx| {
        app.take_in_accounts(&accounts::entries(), cx);
        app.take_in_default_account(Some(accounts::work()), cx);
        app.start_new_automation(cx);
    });
    opened.in_window(|main, window, cx| {
        let view = main.read(cx).automation_view().cloned().unwrap();
        view.update(cx, |view, cx| {
            view.show_tab(AutomationTab::Settings, window, cx);
        });
    });
    opened
}

fn automation_scene(scene: Scene, mode: ThemeMode) -> Opened {
    if matches!(scene, Scene::AutomationAccount) {
        let mut opened = open_new_automation(mode);
        opened.click(975., 443.);
        return opened;
    }
    let tall = matches!(scene, Scene::AutomationApproval);
    let mut opened = open_automation(mode, if tall { 1500. } else { 820. });
    match scene {
        Scene::AutomationProject => opened.click(915., 459.),
        Scene::AutomationAddFolder => opened.click(917., 524.),
        Scene::AutomationFolderChip => opened.click(410., 562.),
        Scene::AutomationAccess => opened.click(910., 697.),
        _ => opened.click(937., 771.),
    }
    opened
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let opened = match scene {
        Scene::TaskRow
        | Scene::TaskRowMove
        | Scene::ProjectRow
        | Scene::ProjectActions
        | Scene::AutomationRow
        | Scene::Start
        | Scene::Conflicts => sidebar_scene(scene, mode),
        Scene::Reach
        | Scene::ReachApproval
        | Scene::AttachFolder
        | Scene::FolderChip
        | Scene::Harness
        | Scene::Account => task_scene(scene, mode),
        Scene::ProjectViewActions | Scene::ProjectFolderMode | Scene::ProjectAttach => {
            project_scene(scene, mode)
        }
        Scene::AutomationProject
        | Scene::AutomationAddFolder
        | Scene::AutomationFolderChip
        | Scene::AutomationAccess
        | Scene::AutomationApproval
        | Scene::AutomationAccount => automation_scene(scene, mode),
    };
    opened.save(path);
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_menus() {
    render_each(
        &[
            (Scene::TaskRow, "surface-task-row-menu"),
            (Scene::TaskRowMove, "surface-task-row-move-menu"),
            (Scene::ProjectRow, "surface-project-row-menu"),
            (Scene::ProjectActions, "surface-project-actions-menu"),
            (Scene::AutomationRow, "surface-automation-row-menu"),
            (Scene::Start, "surface-start-menu"),
            (Scene::Conflicts, "surface-conflict-copies-menu"),
            (Scene::Reach, "surface-reach-menu"),
            (Scene::ReachApproval, "surface-reach-approval-menu"),
            (Scene::AttachFolder, "surface-attach-folder-menu"),
            (Scene::FolderChip, "surface-folder-chip-menu"),
            (Scene::Harness, "surface-harness-menu"),
            (Scene::Account, "surface-account-menu"),
            (
                Scene::ProjectViewActions,
                "surface-project-view-actions-menu",
            ),
            (Scene::ProjectFolderMode, "surface-project-folder-mode-menu"),
            (Scene::ProjectAttach, "surface-project-attach-folder-menu"),
            (Scene::AutomationProject, "surface-automation-project-menu"),
            (
                Scene::AutomationAddFolder,
                "surface-automation-add-folder-menu",
            ),
            (
                Scene::AutomationFolderChip,
                "surface-automation-folder-chip-menu",
            ),
            (Scene::AutomationAccess, "surface-automation-access-menu"),
            (
                Scene::AutomationApproval,
                "surface-automation-approval-menu",
            ),
            (Scene::AutomationAccount, "surface-automation-account-menu"),
        ],
        render,
    );
    super::surfaces_pickers::render_the_pickers();
}
