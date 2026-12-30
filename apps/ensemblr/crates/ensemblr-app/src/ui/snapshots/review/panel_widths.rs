//! The right panel at set widths (ADR 0291): its tabs stretched over the
//! whole bar with the tools floating, narrowest and at the widest that
//! stretches; wider, with tools that float because they don't fit the bar;
//! and at its widest, with every tool in the bar. The rows of a scrolled
//! list run under the tools, in increased contrast too.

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

/// A panel past the stretch width, too narrow for a chip and a picker in
/// the bar.
const FLOATS_WIDE: f32 = 620.;

/// How many files the long lists hold: more than any window shows.
const MANY: usize = 80;

/// How far the scrolled scenes scroll: past the room at the top, to where
/// a row is half under the tools.
const SCROLLED: f32 = 250.;

/// The sizes whose window leaves a panel [`FLOATS_WIDE`] its width.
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
        scene("panel-620-floating", WIDE, |c, w, cx| {
            changes(FLOATS_WIDE, true, c, w, cx)
        }),
        scene("panel-960-bar", WIDEST, |c, w, cx| {
            changes(RIGHT_MAX, true, c, w, cx)
        }),
    ]
}

/// Opens the worktree picker's menu, whose button is among the tools.
fn open_picker(driver: &mut Driver<'_>) {
    driver.click("changes-worktree");
}

/// The scenes with the tools in the bar of the widest panel: one under the
/// pointer, one with the keyboard on it and one with its menu open.
fn in_bar() -> Vec<Surface> {
    let scene = |name, act| Surface {
        name,
        sizes: WIDEST,
        chromes: Chromes::Both,
        build: |c, w, cx| changes(RIGHT_MAX, true, c, w, cx),
        act: Some(act),
    };
    vec![
        scene("panel-960-hover", |d| d.hover("changes-grouping")),
        scene("panel-960-focus", |d| {
            d.tab_to("change-merge.rs");
            d.keys("shift-tab");
            d.keys("shift-tab");
        }),
        scene("panel-960-menu", open_picker),
    ]
}

/// The scenes a person's input makes. Shift+Tab reaches the tools from the
/// first row, as Tab goes from them to it.
pub(in crate::ui::snapshots) fn surfaces() -> Vec<Surface> {
    floating().into_iter().chain(in_bar()).collect()
}

/// The scenes with the tools floating in the narrowest panel, over rows
/// scrolled under them but for the keyboard's and the menu's.
fn floating() -> Vec<Surface> {
    vec![
        Surface::both("panel-320-scrolled", long_list, Some(scroll)),
        Surface::both("panel-320-files", long_tree, None),
        Surface::both(
            "panel-320-files-scrolled",
            long_tree,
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
                long_list(c, w, cx)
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
            long_list,
            Some(|d| {
                scroll(d);
                d.hover("changes-grouping");
            }),
        ),
        Surface::both(
            "panel-320-focus",
            long_list,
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

/// Changes of one commit in a panel `width` wide, its chip among the tools,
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

/// The narrowest panel over more changed files than it shows.
fn long_list(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = sized(RIGHT_MIN, false, (chrome, w, cx));
    review.update(cx, |review, cx| {
        let files = (0..MANY)
            .map(|n| file(&format!("src/panels/part_{n:02}.rs"), Modified, 48, 12))
            .collect();
        review.receive_changes(list(files, &[]), cx);
    });
    main.into()
}

/// The narrowest panel on All files, over a root of more files than it shows,
/// with Go to file alone in the bar.
fn long_tree(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = sized(RIGHT_MIN, false, (chrome, w, cx));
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
