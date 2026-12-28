//! Scenes the guides picture for the review list, each at 1440x900 unless
//! the element only shows in a narrow window.

mod changes;
mod chat;
mod dock;
mod menus;

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Entity, Window};

use super::Chromes;
use super::surface::{Act, Build, Surface};
use crate::ui::main_window::MainWindow;

/// The one size a guide picture is taken at.
const GUIDE: [(&str, f32, f32); 1] = [SIZES[2]];

/// The smallest window, for what only a narrow one shows.
const NARROW: [(&str, f32, f32); 1] = [SIZES[0]];

/// Returns the guide scenes of the review list.
pub(super) fn surfaces() -> Vec<Surface> {
    [
        changes::surfaces(),
        chat::surfaces(),
        dock::surfaces(),
        menus::surfaces(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Returns the guide scene `name`, which `build` builds and `act` opens.
fn guide(name: &'static str, build: Build, act: Option<Act>) -> Surface {
    Surface {
        name,
        sizes: &GUIDE,
        chromes: Chromes::Both,
        build,
        act,
    }
}

/// Builds the view of the existing scene `name` in `chrome`, `window` and
/// `cx`.
///
/// # Panics
///
/// When no scene is called `name`.
fn existing(name: &str, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let build = super::scenes()
        .into_iter()
        .find(|scene| scene.name == name)
        .unwrap_or_else(|| panic!("no scene is called {name:?}"))
        .build;
    build(chrome, window, cx)
}

/// Returns the Main window that `view` is.
///
/// # Panics
///
/// When `view` is something else.
fn main_of(view: &AnyView) -> Entity<MainWindow> {
    view.clone()
        .downcast::<MainWindow>()
        .unwrap_or_else(|_| panic!("the scene isn't a Main window"))
}
