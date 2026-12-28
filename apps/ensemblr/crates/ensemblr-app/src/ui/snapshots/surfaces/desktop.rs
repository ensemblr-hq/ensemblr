//! The desktop helper's states (climb 3): General's Open at login where
//! the app's switch decides and where a Nix configuration does (ADR 0143),
//! scrolled into view; and both split buttons, the dock's run button and
//! the title band's Open in, each half hovered. Their menus open in
//! `dock-run-menu`, `surface-dock-run-menu-up` and `open-in-menu`.

use ensemblr_desktop::login::{DecidedBy, OpenAtLogin};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::surface::Surface;
use super::{on, surface};
use crate::app::login::Shown;
use crate::model::workspaces::testing::workspace_id;

/// Every state above.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        surface("settings-general-login-switch", general_switch, |d| {
            d.scroll_into_view("open-at-login", "settings-pane");
        }),
        surface("settings-general-login-nix", general_nix, |d| {
            d.scroll_into_view("open-at-login", "settings-pane");
        }),
        surface("hover-dock-run", on("dock-run"), |d| d.hover("dock-run")),
        surface("hover-dock-run-more", on("dock-run"), |d| {
            d.hover("dock-run-more");
        }),
        surface("hover-open-in-primary", on("open-in-targets"), |d| {
            d.hover("open-in-primary");
        }),
        surface("hover-open-in-more", on("open-in-targets"), |d| {
            d.hover("open-in-more");
        }),
        // The split button's menu: five targets with their icons and keys 1
        // to 5, then Copy path and Refresh.
        surface("open-in-menu", on("open-in-targets"), |d| {
            d.click("open-in-more");
        }),
        // Open in… from the row of a Workspace that isn't selected.
        surface("surface-sidebar-open-in", on("open-in-targets"), |d| {
            d.right_click(&format!("workspace-{}", workspace_id(4)));
            d.click_item("open-menu", 2, 0);
        }),
    ]
}

/// General with open at login `login`.
fn general_with(login: OpenAtLogin, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(Shown(login));
    on("settings-general")(chrome, window, cx)
}

/// On, and the app's switch changes it.
fn general_switch(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let login = OpenAtLogin {
        on: true,
        decided_by: DecidedBy::App,
    };
    general_with(login, chrome, window, cx)
}

/// On, and the user's Nix configuration decides.
fn general_nix(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let login = OpenAtLogin {
        on: true,
        decided_by: DecidedBy::Nix,
    };
    general_with(login, chrome, window, cx)
}
