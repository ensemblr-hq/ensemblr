//! A scene for every surface (climb 2, item 3): each menu, dropdown,
//! popover, dialog, toast and tooltip opened the way a person opens it,
//! from the control `ensemblr_ui::probe` finds, by click, right click,
//! hover or key, light and dark at every size. Named
//! `surface-<area>-<thing>`; the forced hover, press and focus states are
//! `hover-*`, `pressed-*` and `focus-ring-*`.

mod board;
mod chat;
mod desktop;
mod issues;
mod review;
mod settings;
mod shell;
mod states;

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::Chromes;
use super::surface::{Act, Driver, Surface};

/// Every surface scene.
pub(super) fn scenes() -> Vec<Surface> {
    [
        shell::scenes(),
        chat::scenes(),
        board::scenes(),
        review::scenes(),
        settings::scenes(),
        states::scenes(),
        states::nested(),
        desktop::scenes(),
        issues::scenes(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Returns the surface scene `name`, which `build` builds and `act` opens,
/// at every size in both chromes.
pub(super) fn surface(
    name: &'static str,
    build: fn(Chrome, &mut Window, &mut App) -> AnyView,
    act: Act,
) -> Surface {
    Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act: Some(act),
    }
}

/// The builder of the existing scene `name`, to open a surface over it.
///
/// # Panics
///
/// When no scene is called `name`.
fn on(name: &str) -> fn(Chrome, &mut Window, &mut App) -> AnyView {
    super::scenes()
        .into_iter()
        .find(|scene| scene.name == name)
        .unwrap_or_else(|| panic!("no scene is called {name:?}"))
        .build
}

/// Opens a dialog with `open`, then checks one is up.
fn dialog(driver: &mut Driver<'_>, open: impl FnOnce(&mut Driver<'_>)) {
    open(driver);
    driver.expect_dialog();
}
