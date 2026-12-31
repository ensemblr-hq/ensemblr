//! Every context menu and dropdown menu of the Main window that no other
//! scene shows open, each opened by the click or right click a person
//! would make, so it sits where the app anchors it: the sidebar's row
//! menus, its "More ways to start" menu, a Project's `…` and Conflict
//! copies; the Task context line's reach picker with its Approval mode
//! submenu, Attach Folder and a Folder chip's mode; the composer's Account
//! menu; the Project view's actions, Folder mode and Attach
//! Folder; and the Automation view's Project, Add Folder, Folder chip,
//! Access level, Approval mode and Account menus. Settings' pickers are in
//! `surfaces_pickers`.

use std::path::Path;

use concierge_client::{TaskInfo, TaskStatus};
use gpui_component::ThemeMode;

use super::surfaces::{Opened, open_main, open_main_at};
use super::{accounts, automation_id, history, projects, task_id, tasks};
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
            "/home/me/Documents/Invoices/totals.conflict-ada-desktop.md".into(),
            "/home/me/Documents/Invoices/summary.conflict-ada-desktop.md".into(),
        ];
        app.projects_loaded(listed, cx);
    })
}

/// The March invoices Task open in `mode`'s theme, with two Accounts and every
/// Harness signed in. While `unsent` it has no message and no Project yet, so
/// its composer offers both.
fn open_task(mode: ThemeMode, unsent: bool) -> Opened {
    let mut opened = open_main(mode, |app, cx| {
        app.take_in_accounts(&accounts::entries(), cx);
        app.take_in_harnesses(
            concierge_core::Harness::ALL.to_vec(),
            Some(concierge_core::Harness::ClaudeCode),
            cx,
        );
        app.select(Some(task_id(1)), cx);
    });
    let started = tasks().remove(0);
    let info = TaskInfo {
        can_change_harness: unsent,
        can_change_account: unsent,
        account: accounts::work(),
        project: started.project.filter(|_| !unsent),
        status: if unsent {
            TaskStatus::Idle
        } else {
            started.status
        },
        ..started
    };
    opened.attach_with(info, if unsent { Vec::new() } else { history() });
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
            // Move to Project's middle, whether a row is 26 px or 1.625 rem.
            opened.hover(300., 525.);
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

/// The window of a `scene` whose menu opens around the composer, in `mode`'s
/// theme.
fn task_scene(scene: Scene, mode: ThemeMode) -> Opened {
    let mut opened = open_task(mode, matches!(scene, Scene::Account));
    match scene {
        Scene::Reach => opened.click(477., 791.),
        Scene::ReachApproval => {
            opened.click(477., 791.);
            opened.hover(477., 729.);
        }
        Scene::AttachFolder => opened.click_probed("task-attach-folder"),
        Scene::FolderChip => opened.click_probed("project-folder-mode-0"),
        _ => opened.click(580., 750.),
    }
    opened
}

fn project_scene(scene: Scene, mode: ThemeMode) -> Opened {
    let mut opened = super::project::open(ProjectTab::Folders, mode);
    opened.redraw();
    match scene {
        Scene::ProjectViewActions => opened.click(975., 59.),
        Scene::ProjectFolderMode => opened.click(858., 252.),
        _ => opened.click(335., 310.),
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

/// Opens an Automation's view in `mode` with the menu or popup that `scene`
/// names, and returns it for capture.
fn automation_scene(scene: Scene, mode: ThemeMode) -> Opened {
    if matches!(scene, Scene::AutomationAccount) {
        let mut opened = open_new_automation(mode);
        opened.click_probed("automation-account");
        return opened;
    }
    let tall = matches!(scene, Scene::AutomationApproval);
    let mut opened = open_automation(mode, if tall { 1500. } else { 820. });
    match scene {
        Scene::AutomationProject => opened.click_probed("automation-project"),
        Scene::AutomationAddFolder => opened.click_probed("automation-add-folder"),
        Scene::AutomationFolderChip => opened.click_probed("folder-mode-0"),
        Scene::AutomationAccess => opened.click_probed("automation-access"),
        _ => opened.click_probed("automation-approval"),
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
    super::render_scenes(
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
