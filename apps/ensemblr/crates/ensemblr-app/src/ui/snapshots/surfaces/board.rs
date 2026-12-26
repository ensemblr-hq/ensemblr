//! The Board's surfaces: its toolbar's dropdowns, the Project facet, the
//! issue view and the team, each opened by a click on its button; and
//! where the wells don't all fit, the column navigator open, folded into
//! Filters at the smallest size, the only one where they don't.

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::Chromes;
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
            d.click_or("board-issue-view", "board-filters");
        }),
        surface("surface-board-team", teams, |d| {
            d.click_or("board-team", "board-filters");
        }),
        narrow("surface-board-columns-nav", |d| {
            d.click_or("board-columns-nav", "board-filters");
        }),
    ]
}

/// The size where the wells run past the Board's edge: at 1280 they fit.
const NARROW: [(&str, f32, f32); 1] = [SIZES[0]];

/// A surface of the full Board, only where its wells don't all fit.
fn narrow(name: &'static str, act: super::super::surface::Act) -> Surface {
    Surface {
        name,
        sizes: &NARROW,
        chromes: Chromes::Both,
        build: board,
        act: Some(act),
    }
}

/// Fifty cards over five columns.
pub(super) fn board(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(crowded(), |_, _| {}, chrome, window, cx)
}
