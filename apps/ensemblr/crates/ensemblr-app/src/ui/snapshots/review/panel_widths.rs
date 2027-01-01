//! The right panel at set widths (ADR 0291, ADR 0333): its tabs stretched
//! over the whole strip, narrowest and at the widest that stretches, with the
//! island as wide as the panel; wider, with the tabs to the left and the
//! island capped and centred. The rows of a scrolled list run under the
//! island, and beside it when it is capped, in increased contrast too.

use ensemblr_client::{DirEntryKind, DirListing};
use ensemblr_core::WorktreeName;
use ensemblr_core::review::ChangeStatus::Modified;
use ensemblr_core::review::DiffSource;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::theme::{self, CodeTheme, Contrast, Look, Palette};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Entity, Window};

use super::agents::{agents_worktrees_placed, child_id, child_worktrees};
use super::{data, fixtures, window_of};
use crate::model::layout::{RIGHT_DEFAULT_MAX, RIGHT_MAX, RIGHT_MIN};
use crate::model::review::PanelTab;
use crate::model::review::changes::testing::{file, list};
use crate::model::workspaces::testing::workspace_id;
use crate::state::review::ReviewState;
use crate::ui::main_window::MainWindow;
use crate::ui::snapshots::surface::{Driver, Surface};
use crate::ui::snapshots::{Chromes, Scene};

/// A panel just past the stretch width and the island's cap.
const PAST: f32 = 620.;

/// How many files the long lists hold: more than any window shows.
const MANY: usize = 80;

/// How far the scrolled scenes scroll: past the room at the top, to where
/// a row is half under the tools.
const SCROLLED: f32 = 250.;

/// The sizes whose window leaves a panel [`PAST`] its width.
const WIDE: &[(&str, f32, f32)] = &[SIZES[2], SIZES[3], SIZES[4]];

/// The sizes whose window leaves a panel its widest.
const WIDEST: &[(&str, f32, f32)] = &[SIZES[3], SIZES[4]];

/// The scenes that show the panel as it stands.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, sizes, build| Scene {
        name,
        sizes,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("panel-320-commit", &SIZES, |c, w, cx| {
            changes(RIGHT_MIN, false, c, w, cx)
        }),
        scene("panel-320-picker", &SIZES, |c, w, cx| {
            changes(RIGHT_MIN, true, c, w, cx)
        }),
        scene("panel-560-commit", WIDE, |c, w, cx| {
            changes(RIGHT_DEFAULT_MAX, false, c, w, cx)
        }),
        scene("panel-620-picker", WIDE, |c, w, cx| {
            changes(PAST, true, c, w, cx)
        }),
        scene("panel-960-picker", WIDEST, |c, w, cx| {
            changes(RIGHT_MAX, true, c, w, cx)
        }),
    ]
}

/// Opens the worktree picker's menu, whose button is among the tools.
fn open_picker(driver: &mut Driver<'_>) {
    driver.click("changes-worktree");
}

/// The scenes of the widest panel, whose island is capped: rows scrolled
/// under and beside it, All files, and the worktree menu open.
fn widest() -> Vec<Surface> {
    let scene = |name, build, act| Surface {
        name,
        sizes: WIDEST,
        chromes: Chromes::Both,
        build,
        act,
    };
    vec![
        scene(
            "panel-960-scrolled",
            |c, w, cx| long_list(RIGHT_MAX, c, w, cx),
            Some(scroll),
        ),
        scene(
            "panel-960-files",
            |c, w, cx| long_tree(RIGHT_MAX, c, w, cx),
            None,
        ),
        scene(
            "panel-960-menu",
            |c, w, cx| changes(RIGHT_MAX, true, c, w, cx),
            Some(open_picker),
        ),
    ]
}

/// The scenes a person's input makes. Shift+Tab reaches the tools from the
/// first row, as Tab goes from them to it.
pub(in crate::ui::snapshots) fn surfaces() -> Vec<Surface> {
    narrowest().into_iter().chain(widest()).collect()
}

/// The scenes of the narrowest panel, over a list at its top and over rows
/// scrolled under the island.
fn narrowest() -> Vec<Surface> {
    vec![
        Surface::both(
            "panel-320-scrolled",
            |c, w, cx| long_list(RIGHT_MIN, c, w, cx),
            Some(scroll),
        ),
        Surface::both(
            "panel-320-files",
            |c, w, cx| long_tree(RIGHT_MIN, c, w, cx),
            None,
        ),
        Surface::both(
            "panel-320-files-scrolled",
            |c, w, cx| long_tree(RIGHT_MIN, c, w, cx),
            Some(|d| {
                d.scroll_down("file-part_03.rs", SCROLLED);
                d.move_onto("chat-timeline");
            }),
        ),
        Surface::both(
            "panel-320-contrast",
            |c, w, cx| {
                let (palette, code) = (Palette::default(), CodeTheme::default());
                theme::apply(Look::Ensemblr, palette, Contrast::Increased, code, cx);
                long_list(RIGHT_MIN, c, w, cx)
            },
            Some(scroll),
        ),
        Surface::both(
            "panel-320-menu",
            |c, w, cx| changes(RIGHT_MIN, true, c, w, cx),
            Some(open_picker),
        ),
        Surface::both(
            "panel-320-hover",
            |c, w, cx| long_list(RIGHT_MIN, c, w, cx),
            Some(|d| {
                scroll(d);
                d.hover("changes-grouping");
            }),
        ),
        Surface::both(
            "panel-320-focus",
            |c, w, cx| long_list(RIGHT_MIN, c, w, cx),
            Some(|d| {
                d.tab_to("change-part_00.rs");
                d.keys("shift-tab");
                d.keys("shift-tab");
            }),
        ),
    ]
}

/// Scrolls the long list so its rows run under the tools, and leaves the
/// pointer between two of them, over no control and no row.
fn scroll(driver: &mut Driver<'_>) {
    driver.scroll_down("change-part_03.rs", SCROLLED);
    driver.move_onto("panel-tools-floating");
}

/// The Main window with a panel `width` wide on Changes, over Child
/// worktrees when `children`, one with a name longer than the picker shows.
fn sized(
    width: f32,
    children: bool,
    (chrome, w, cx): (Chrome, &mut Window, &mut App),
) -> (Entity<MainWindow>, Entity<ReviewState>) {
    let app = if children {
        let mut children = child_worktrees();
        if let (Some(first), Ok(name)) = (
            children.first_mut(),
            WorktreeName::new("splice-the-diff-rows-on-change"),
        ) {
            first.name = name;
        }
        agents_worktrees_placed(children, &[])
    } else {
        fixtures::crowded()
    };
    let (main, review) = window_of(app, chrome, true, PanelTab::Changes, w, cx);
    if let Some(layout) = review.read(cx).layout().cloned() {
        layout.update(cx, |layout, cx| {
            layout.update(|saved| saved.right_panel_width = Some(width), cx);
        });
    }
    (main, review)
}

/// Changes of one commit in a panel `width` wide, named on the island,
/// with a long-named child picked when `picker`.
fn changes(width: f32, picker: bool, chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = sized(width, picker, (chrome, w, cx));
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        if picker {
            review.pick_worktree(workspace, Some(child_id(1)), cx);
        }
        if let Some(commit) = data::commits().first() {
            let source = DiffSource::Commit { commit: commit.id };
            review.update_view(workspace, |view| view.source = source, cx);
        }
        review.receive_changes(rows_only(), cx);
    });
    main.into()
}

/// The fixture's changed files without its stopped merge, whose banner
/// would stand over the rows.
fn rows_only() -> ensemblr_client::ChangeList {
    ensemblr_client::ChangeList {
        operation: None,
        ..data::changes()
    }
}

/// A panel `width` wide over more changed files than it shows.
fn long_list(width: f32, chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = sized(width, false, (chrome, w, cx));
    review.update(cx, |review, cx| {
        let files = (0..MANY)
            .map(|n| file(&format!("src/panels/part_{n:02}.rs"), Modified, 48, 12))
            .collect();
        review.receive_changes(list(files, &[]), cx);
    });
    main.into()
}

/// A panel `width` wide on All files, over a root of more files than it shows,
/// with Go to file alone on the island.
fn long_tree(width: f32, chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = sized(width, false, (chrome, w, cx));
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        let root = DirListing {
            dir: None,
            entries: (0..MANY)
                .map(|n| data::entry(&format!("part_{n:02}.rs"), DirEntryKind::File, false))
                .collect(),
            more: 0,
        };
        review.receive_listing(workspace, root, 0, cx);
        review.update_view(workspace, |view| view.tab = PanelTab::AllFiles, cx);
    });
    main.into()
}
