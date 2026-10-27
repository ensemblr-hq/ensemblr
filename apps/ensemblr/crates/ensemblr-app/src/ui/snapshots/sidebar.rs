//! The sidebar scenes (phase 7, Builder B): the footer's health popover
//! and a Workspace row's menu, from the command table (plan §4.1 #6, #7).

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window, point, px};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::workspaces::testing::workspace_id;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Every sidebar scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("health-popover", health_popover),
        scene("row-menu", row_menu),
    ]
}

/// The footer's popover open: the daemon ready, Claude Code ready, Codex
/// not signed in, Pi not installed.
fn health_popover(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    health_open(main_window(chrome, window, cx), cx)
}

/// Opens the health popover on a fixture's Main window.
pub(super) fn health_open(main: Entity<MainWindow>, cx: &mut App) -> AnyView {
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| sidebar.set_health_open(true, cx));
    main.into()
}

/// The crowded sidebar with one row's menu open beside it.
fn row_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let main = main_window(chrome, window, cx);
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| {
        sidebar.open_menu(workspace_id(4), point(px(188.), px(426.)), window, cx);
    });
    main.into()
}

/// A crowded main window shared by the sidebar overlays.
fn main_window(chrome: Chrome, window: &mut Window, cx: &mut App) -> Entity<MainWindow> {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
}
