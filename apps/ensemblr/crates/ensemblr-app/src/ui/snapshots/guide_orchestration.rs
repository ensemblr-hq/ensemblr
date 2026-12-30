//! Scenes the guides picture for the orchestration list: the Agents tab and
//! its menus, the Child worktree dialogs, the delegation and compute queue
//! settings, the menus of Where automations run and Issue pickup, and the
//! README's Main window.

mod agents;
mod dialogs;
mod readme;
mod settings;

use ensemblr_ui::snapshots::SIZES;

use super::Chromes;
use super::surface::{Act, Build, Surface};

/// The one size a guide pictures, 1440x900.
const GUIDE: [(&str, f32, f32); 1] = [SIZES[2]];

/// A guide scene.
///
/// # Arguments
///
/// * `name` - its name.
/// * `build` - what draws the window.
/// * `act` - what a person does then, if anything.
///
/// # Returns
///
/// The scene at the guide size in both chromes.
fn guide(name: &'static str, build: Build, act: Option<Act>) -> Surface {
    Surface {
        name,
        sizes: &GUIDE,
        chromes: Chromes::Both,
        build,
        act,
    }
}

/// Returns the builder of the scene called `name` in `list`.
///
/// # Panics
///
/// When no scene there has that name.
fn built_by(list: Vec<Surface>, name: &str) -> Build {
    list.into_iter()
        .find(|scene| scene.name == name)
        .unwrap_or_else(|| panic!("no scene is called {name:?}"))
        .build
}

/// Returns the builder of the plain scene called `name`.
fn on(name: &str) -> Build {
    built_by(
        super::scenes().into_iter().map(Surface::from).collect(),
        name,
    )
}

/// Returns the guide scenes of the orchestration list.
pub(super) fn surfaces() -> Vec<Surface> {
    [
        agents::surfaces(),
        dialogs::surfaces(),
        settings::surfaces(),
        readme::surfaces(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
