//! The guides' shots of surfaces no other scene opens: the Linux menu's six
//! submenus, the open pickers, and a few screens, notices and questions.

mod menus;
mod pickers;
mod states;

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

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

/// Builds the plain scene called `name` with `chrome`, in `window` through
/// `cx`. Returns its view.
///
/// # Panics
///
/// When no scene has that name.
fn existing(name: &str, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let scene = super::scenes()
        .into_iter()
        .find(|scene| scene.name == name)
        .unwrap_or_else(|| panic!("no scene is called {name:?}"));
    (scene.build)(chrome, window, cx)
}

/// Returns this list's scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    [menus::surfaces(), pickers::surfaces(), states::surfaces()]
        .into_iter()
        .flatten()
        .collect()
}
