//! The sidebar's surfaces: the New project dropdown, a Workspace row's
//! and a Project header's right-click menus with a submenu, and the
//! Rename, Archive and Delete repository dialogs those menus open; the
//! footer's health popover.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::sidebar::main_window;
use super::super::surface::{Driver, Surface};
use super::{dialog, surface};
use crate::model::workspaces::testing::{project_id, workspace_id};

/// Every sidebar surface.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        surface("surface-sidebar-new-project", crowded, |d| {
            d.click("new-project");
        }),
        surface("surface-sidebar-workspace-menu", crowded, |d| {
            open_row_menu(d);
        }),
        surface("surface-sidebar-workspace-menu-keys", crowded, |d| {
            // ↓ moves the menu's highlight, not the sidebar's keyboard.
            open_row_menu(d);
            d.keys("down down");
        }),
        surface("surface-sidebar-workspace-submenu", crowded, |d| {
            open_row_menu(d);
            // Open, Open in primary, Open in… | Pin, Rename…, Copy ▸ | Move to ▸.
            d.hover_item("open-menu", 6, 2);
        }),
        surface("surface-sidebar-health", crowded, |d| d.click("health")),
        Surface {
            chromes: super::super::Chromes::Linux,
            ..surface(
                "surface-linux-main-menu-file",
                super::on("linux-main-menu"),
                |d| {
                    // Ensemblr ▸, File ▸: the File submenu.
                    d.hover_item("main-menu", 1, 0);
                },
            )
        },
        surface(
            "surface-open-in-none",
            super::super::open_in::no_targets,
            |d| {
                // Nothing found: the primary opens the menu, which says so
                // and offers to look again, instead of failing a launch.
                d.click("open-in-primary");
            },
        ),
        surface("surface-sidebar-project-menu", crowded, |d| {
            d.right_click(&project());
        }),
        surface("surface-sidebar-rename", crowded, |d| {
            dialog(d, |d| {
                open_row_menu(d);
                d.click_item("open-menu", 4, 1);
            });
            // Any dialog passes `dialog`: a moved row would open another.
            d.find("rename-dialog");
        }),
        surface("surface-sidebar-archive", crowded, |d| {
            dialog(d, |d| {
                open_row_menu(d);
                // Archive… is the last item, below Move to… (which the
                // menu's eleven rows push a pixel or so off `click_item`'s
                // pitch).
                d.click_last_item("open-menu");
            });
            d.find("dialog-ok");
        }),
        surface("surface-sidebar-delete-repository", crowded, |d| {
            dialog(d, |d| {
                d.right_click(&project());
                // New workspace, Create from…, Workspace archive, Repository
                // settings | Delete repository….
                d.click_item("open-menu", 4, 1);
            });
            d.find("delete-repository-dialog");
        }),
    ]
}

/// The crowded sidebar, nothing open.
pub(super) fn crowded(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(chrome, window, cx).into()
}

/// The fourth Workspace's row, where the sidebar shows it.
fn row() -> String {
    format!("workspace-{}", workspace_id(4))
}

/// The first Project's header.
fn project() -> String {
    format!("project-{}", project_id(1))
}

/// Right-clicks the fourth Workspace's row.
fn open_row_menu(d: &mut Driver<'_>) {
    d.right_click(&row());
}
