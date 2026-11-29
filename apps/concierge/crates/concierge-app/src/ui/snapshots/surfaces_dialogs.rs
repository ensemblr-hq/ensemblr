//! Every confirmation no other scene shows open, each asked by the click
//! that asks it in the app: deleting a Project from its row menu, an
//! Automation from its header, a Memory file and a Skill; detaching a
//! Project's Folder; unpublishing a copy; removing a Collaborator; signing
//! another Machine out, making a new Recovery key, removing an Account
//! here and signing out on this Machine only; and moving a Task's file to
//! the trash.

use std::path::Path;

use gpui_component::ThemeMode;

use super::settings::{self, Scene as Settings};
use super::surfaces::{Opened, topmost_probed};
use super::surfaces_menus::{open_automation, sidebar};
use super::surfaces_pickers::open_skills;
use super::surfaces_popovers::open_publish_panel;
use crate::model::projects::screen::ProjectTab;

/// Which question the window asks.
#[derive(Clone, Copy)]
enum Scene {
    DeleteProject,
    DeleteAutomation,
    Detach,
    DeleteMemory,
    Unpublish,
    RemoveCollaborator,
    DeleteSkill,
    SignMachineOut,
    NewRecoveryKey,
    RemoveHere,
    ForgetHere,
    MoveToTrash,
}

/// The window the question is asked over, and where the click lands.
fn opened(scene: Scene, mode: ThemeMode) -> (Opened, (f32, f32)) {
    match scene {
        Scene::DeleteProject => {
            let mut opened = sidebar(mode);
            opened.right_click(230., 251.);
            (opened, (280., 451.))
        }
        Scene::DeleteAutomation => (open_automation(mode, 820.), (975., 59.)),
        Scene::Detach => (
            super::project::open(ProjectTab::Folders, mode),
            (955., 252.),
        ),
        Scene::DeleteMemory => (super::project::open(ProjectTab::Memory, mode), (962., 287.)),
        Scene::Unpublish => (open_publish_panel(mode, true), (1102., 273.)),
        Scene::RemoveCollaborator => (super::collaborators::open_as_starter(mode), (1028., 355.)),
        Scene::DeleteSkill => (open_skills(mode, false), (1112., 285.)),
        Scene::SignMachineOut => (accounts_with_details(mode), (1092., 544.)),
        Scene::NewRecoveryKey => (accounts_with_details(mode), (1033., 687.)),
        Scene::RemoveHere => (
            settings::open(Settings::AccountSignedOutElsewhere, mode),
            (622., 562.),
        ),
        Scene::ForgetHere => (
            settings::open(Settings::AccountSignOutFailed, mode),
            (671., 480.),
        ),
        Scene::MoveToTrash => (settings::open(Settings::Storage, mode), (1120., 676.)),
    }
}

/// Renders `scene` in `mode` to `path`: its window, then the click that
/// asks the question. The Memory's trash button, Unpublish, a
/// collaborator's Remove, a Skill's Delete, the open Account's New
/// recovery key, a Machine's Sign out, Remove anyway, Sign out here only and
/// a Storage row's Move to trash are found by their probes, since longer
/// words in another language move them.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut opened, (x, y)) = opened(scene, mode);
    opened.redraw();
    match scene {
        Scene::DeleteMemory => {
            opened.click_probed_for_dialog("delete-memory-canton-deductions.md");
        }
        Scene::Unpublish => opened.click_probed_for_dialog("published-copy-unpublish-0"),
        Scene::RemoveCollaborator => opened.click_probed_for_dialog("collaborator-remove-1"),
        Scene::DeleteSkill => opened.click_probed_for_dialog("delete-skill-tax-prep"),
        Scene::NewRecoveryKey => {
            opened.click_probed_for_dialog(&topmost_probed("new-recovery-key-"));
        }
        Scene::SignMachineOut => {
            opened.click_probed_for_dialog(&topmost_probed("sign-out-machine-"));
        }
        Scene::RemoveHere => opened.click_probed_for_dialog(&topmost_probed("remove-anyway-")),
        Scene::ForgetHere => opened.click_probed_for_dialog(&topmost_probed("forget-account-")),
        Scene::MoveToTrash => opened.click_probed_for_dialog(&topmost_probed("trash-")),
        _ => opened.click_for_dialog(x, y),
    }
    opened.save(path);
}

/// Settings' Account pane with two Accounts, the first one's Details open
/// on its Machines and Recovery key.
fn accounts_with_details(mode: ThemeMode) -> Opened {
    let mut opened = settings::open(Settings::AccountsSeveral, mode);
    opened.redraw();
    opened.click_probed(&topmost_probed("account-details-"));
    opened
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_dialogs() {
    super::render_scenes(
        &[
            (Scene::DeleteProject, "surface-delete-project-dialog"),
            (Scene::DeleteAutomation, "surface-delete-automation-dialog"),
            (Scene::Detach, "surface-detach-folder-dialog"),
            (Scene::DeleteMemory, "surface-delete-memory-file-dialog"),
            (Scene::Unpublish, "surface-unpublish-dialog"),
            (
                Scene::RemoveCollaborator,
                "surface-remove-collaborator-dialog",
            ),
            (Scene::DeleteSkill, "surface-delete-skill-dialog"),
            (Scene::SignMachineOut, "surface-sign-machine-out-dialog"),
            (Scene::NewRecoveryKey, "surface-new-recovery-key-dialog"),
            (Scene::RemoveHere, "surface-remove-account-here-dialog"),
            (Scene::ForgetHere, "surface-sign-out-here-only-dialog"),
            (Scene::MoveToTrash, "surface-move-to-trash-dialog"),
        ],
        render,
    );
}
