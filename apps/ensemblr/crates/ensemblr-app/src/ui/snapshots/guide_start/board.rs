//! The narrow Board's Filters menu, over the issue filters and over the
//! column navigator it folds in.

use ensemblr_client::integrations::TrackersEvent;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::Chromes;
use super::super::board::on_board;
use super::super::fixtures::crowded;
use super::super::surface::Surface;
use crate::model::workspaces::testing::project_id;

/// The smallest size, where the Board folds its filters into one menu.
const NARROW: &[(&str, f32, f32)] = &[SIZES[0]];

/// Returns the narrow Board's guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    let narrow = |name, build| Surface {
        name,
        sizes: NARROW,
        chromes: Chromes::Both,
        build,
        act: Some(|driver| driver.click("board-filters")),
    };
    vec![
        narrow("guide-start-board-filters", with_issues),
        narrow("guide-start-board-columns", |chrome, window, cx| {
            on_board(crowded(), |_, _| {}, chrome, window, cx)
        }),
    ]
}

/// Returns the Board over a Backlog of several organizations' issues, so the
/// Filters menu has issue views and teams.
fn with_issues(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_board(
        crowded(),
        |app, _| {
            crate::state::trackers::receive(
                &mut app.trackers.backlog,
                TrackersEvent::Resubscribed {
                    issues: crate::ui::create_from::testing::mixed_backlog(project_id(1), (1, 2)),
                    freshness: Vec::new(),
                },
            );
        },
        chrome,
        window,
        cx,
    )
}
