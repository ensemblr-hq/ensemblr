//! The Board's surfaces: its toolbar's two dropdowns, the Project facet
//! and the issue view, each opened by a click on its button.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::board::on_board;
use super::super::fixtures::crowded;
use super::super::integrations_trackers::{backlog, teams};
use super::super::surface::Surface;
use super::surface;

/// Every Board surface.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        surface("surface-board-facet", board, |d| d.click("board-facet")),
        surface("surface-board-issue-view", backlog, |d| {
            d.click("board-issue-view");
        }),
        surface("surface-board-team", teams, |d| d.click("board-team")),
    ]
}

/// Fifty cards over five columns.
fn board(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(crowded(), |_, _| {}, chrome, window, cx)
}
