//! The sidebar scenes (phase 7, Builder B): a Workspace row's menu, from
//! the command table (plan §4.1 #7).

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window, point, px};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::workspaces::testing::workspace_id;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Every sidebar scene.
pub(super) fn scenes() -> Vec<Scene> {
    vec![Scene {
        name: "row-menu",
        sizes: &SIZES,
        chromes: Chromes::Both,
        build: row_menu,
    }]
}

/// The crowded sidebar with one row's menu open beside it.
fn row_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| {
        sidebar.open_menu(workspace_id(4), point(px(188.), px(426.)), window, cx);
    });
    main.into()
}
