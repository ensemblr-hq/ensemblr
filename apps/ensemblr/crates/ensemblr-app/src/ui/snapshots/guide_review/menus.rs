//! The Linux title band's menu, open on the submenus the guides picture.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::{existing, guide, main_of};
use crate::ui::snapshots::Chromes;
use crate::ui::snapshots::surface::Surface;

/// Returns this file's scenes, Linux's only: macOS has no menu in the
/// window.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        Surface {
            chromes: Chromes::Linux,
            ..guide(
                "guide-rev-file-pull-request-menu",
                |c, w, cx| existing("linux-main-menu", c, w, cx),
                Some(|d| {
                    d.hover_item("main-menu", 1, 0);
                    d.scroll_beside("main-menu", 320., 200., 2_000.);
                    d.hover_beside("main-menu", 216., 146.);
                }),
            )
        },
        Surface {
            chromes: Chromes::Linux,
            ..guide(
                "guide-rev-view-run-menu",
                view_menu,
                Some(|d| {
                    d.hover_item("main-menu", 3, 0);
                    d.scroll_beside("main-menu", 320., 300., 300.);
                    d.hover_beside("main-menu", 180., 269.);
                }),
            )
        },
    ]
}

/// The title band's menu over a Workspace that has run scripts.
fn view_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let view = existing("dock-collapsed", chrome, window, cx);
    main_of(&view).update(cx, |main, cx| main.open_main_menu(window, cx));
    view
}
