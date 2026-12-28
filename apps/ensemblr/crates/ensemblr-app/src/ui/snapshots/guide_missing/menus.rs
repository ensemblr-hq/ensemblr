//! The Linux title band's menu, open on each of its six submenus, on a window
//! tall enough to hold the longest one.

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::existing;
use crate::ui::snapshots::Chromes;
use crate::ui::snapshots::surface::{Act, Surface};

/// A window that holds a whole submenu.
const TALL: [(&str, f32, f32); 1] = [SIZES[4]];

/// Returns the Linux window with its menu button, built from `chrome`,
/// `window` and `cx`, and without key bindings.
///
/// The shots are rendered on a Mac, where the text field's own Copy binding
/// would draw `⌘C` in the Linux menu.
fn unbound(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.clear_key_bindings();
    existing("linux-main-menu", chrome, window, cx)
}

/// A shot of the menu called `name`, which `act` opens. Returns the scene,
/// Linux's only: macOS has no menu in the window.
fn menu(name: &'static str, act: Act) -> Surface {
    Surface {
        name,
        sizes: &TALL,
        chromes: Chromes::Linux,
        build: unbound,
        act: Some(act),
    }
}

/// Returns a scene for each submenu.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        menu("guide-menu-app", |d| d.hover_item("main-menu", 0, 0)),
        menu("guide-menu-file", |d| d.hover_item("main-menu", 1, 0)),
        menu("guide-menu-edit", |d| d.hover_item("main-menu", 2, 0)),
        menu("guide-menu-view", |d| d.hover_item("main-menu", 3, 0)),
        menu("guide-menu-window", |d| d.hover_item("main-menu", 4, 0)),
        menu("guide-menu-file-end", |d| {
            d.hover_item("main-menu", 1, 0);
            d.scroll_beside("main-menu", 320., 200., 2_000.);
        }),
        menu("guide-menu-view-middle", |d| {
            d.hover_item("main-menu", 3, 0);
            d.scroll_beside("main-menu", 320., 300., 420.);
        }),
        menu("guide-menu-view-end", |d| {
            d.hover_item("main-menu", 3, 0);
            d.scroll_beside("main-menu", 320., 300., 2_000.);
        }),
        menu("guide-menu-help", |d| d.hover_item("main-menu", 5, 0)),
    ]
}
