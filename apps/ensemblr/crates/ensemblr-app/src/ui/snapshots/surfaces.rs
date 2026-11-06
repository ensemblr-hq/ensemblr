//! A scene for every surface (climb 2, item 3): each menu, dropdown,
//! popover, dialog, toast and tooltip opened the way a person opens it,
//! from the control `ensemblr_ui::probe` finds, by click, right click,
//! hover or key, light and dark at every size. Named
//! `surface-<area>-<thing>`; the forced hover, press and focus states are
//! `hover-*`, `pressed-*` and `focus-ring-*`.

mod chat;
mod shell;

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::Chromes;
use super::surface::{Act, Driver, Surface};

/// Every surface scene.
pub(super) fn scenes() -> Vec<Surface> {
    [shell::scenes(), chat::scenes()]
        .into_iter()
        .flatten()
        .collect()
}

/// A surface scene at every size, in both chromes.
fn surface(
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

/// Opens a dialog with `open`, then checks one is up.
fn dialog(driver: &mut Driver<'_>, open: impl FnOnce(&mut Driver<'_>)) {
    open(driver);
    driver.expect_dialog();
}
