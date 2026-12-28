//! The Workspace row menu with each of its submenus open.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window, point, px};

use super::super::fixtures::crowded;
use super::super::surface::Surface;
use super::guide;
use super::shell::main_window;
use crate::model::workspaces::testing::workspace_id;

/// The open row menu's probe.
const MENU: &str = "open-menu";

/// Returns the sidebar's guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide(
            "guide-start-menu-status",
            row_menu,
            Some(|driver| driver.hover_item(MENU, 7, 2)),
        ),
        guide(
            "guide-start-menu-copy",
            row_menu,
            Some(|driver| driver.hover_item(MENU, 6, 1)),
        ),
        guide(
            "guide-start-menu-repository",
            row_menu,
            Some(|driver| driver.hover_item(MENU, 8, 2)),
        ),
    ]
}

/// Returns the crowded sidebar with one row's menu open beside it.
fn row_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (_, main) = main_window(crowded(), chrome, window, cx);
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| {
        sidebar.open_menu(workspace_id(4), point(px(188.), px(226.)), window, cx);
    });
    main.into()
}
