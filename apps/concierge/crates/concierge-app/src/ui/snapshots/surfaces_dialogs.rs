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
use super::surfaces::{Opened, render_each};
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
        Scene::DeleteAutomation => (open_automation(mode, 820.), (1251., 59.)),
        Scene::Detach => (
            super::project::open(ProjectTab::Folders, mode),
            (955., 237.),
        ),
        Scene::DeleteMemory => (super::project::open(ProjectTab::Memory, mode), (965., 271.)),
        Scene::Unpublish => (open_publish_panel(mode, true), (1098., 264.)),
        Scene::RemoveCollaborator => (super::collaborators::open_as_starter(mode), (1080., 343.)),
        Scene::DeleteSkill => (open_skills(mode, false), (1196., 271.)),
        Scene::SignMachineOut => (
            settings::open(Settings::AccountsSeveral, mode),
            (1178., 417.),
        ),
        Scene::NewRecoveryKey => (
            settings::open(Settings::AccountsSeveral, mode),
            (1120., 557.),
        ),
        Scene::RemoveHere => (
            settings::open(Settings::AccountSignedOutElsewhere, mode),
            (579., 797.),
        ),
        Scene::ForgetHere => (
            settings::open(Settings::AccountSignOutFailed, mode),
            (620., 328.),
        ),
        Scene::MoveToTrash => (settings::open(Settings::Storage, mode), (1202., 727.)),
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut opened, (x, y)) = opened(scene, mode);
    opened.redraw();
    opened.click(x, y);
    opened.save(path);
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_dialogs() {
    render_each(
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
