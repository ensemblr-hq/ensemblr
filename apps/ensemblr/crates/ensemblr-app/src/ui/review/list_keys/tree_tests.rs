//! The rest of the list keys: ← and → in All files work its folders and
//! never open a file, Shift+F10 opens the menu of the row the keyboard is on
//! below that row and the menu takes the keyboard, and a page's "N more" row
//! is a stop that Tab and the arrows reach, that Enter lists, and whose page
//! the keyboard lands on.

use ensemblr_client::{DirEntryKind, DirListing};
use ensemblr_core::RepoPath;
use ensemblr_ui::focus::RING;
use gpui::{AppContext as _, TestAppContext, VisualTestContext};

use super::tests::{
    Seen, click, draw, enter, entry, listed, open, paths, press, ring_on, row, short_files_beside,
    toggle,
};
use crate::model::workspaces::testing::workspace_id;
use crate::state::review::ReviewState;
use crate::ui::review::files::FilesTab;

/// A root of a folder `a` and the files `f00.rs` and `f01.rs`, and `a`'s
/// first page, `x0.rs` and `x1.rs`, with `more` entries still to list.
fn paged(more: u32) -> Vec<DirListing> {
    let folder = Some(RepoPath::parse("a").unwrap());
    vec![
        DirListing {
            dir: None,
            entries: vec![
                entry("a", DirEntryKind::Directory),
                entry("f00.rs", DirEntryKind::File),
                entry("f01.rs", DirEntryKind::File),
            ],
            more: 0,
        },
        DirListing {
            dir: folder,
            entries: vec![
                entry("a/x0.rs", DirEntryKind::File),
                entry("a/x1.rs", DirEntryKind::File),
            ],
            more,
        },
    ]
}

/// `a`'s next page: `x2.rs` and `x3.rs`, with `more` still to list.
fn next_page(more: u32) -> DirListing {
    DirListing {
        dir: Some(RepoPath::parse("a").unwrap()),
        entries: vec![
            entry("a/x2.rs", DirEntryKind::File),
            entry("a/x3.rs", DirEntryKind::File),
        ],
        more,
    }
}

/// A window showing All files over `listings`, with `a` open when `opened`,
/// in `cx`.
pub(super) fn files_of(
    listings: Vec<DirListing>,
    opened: bool,
    cx: &mut TestAppContext,
) -> (gpui::Entity<ReviewState>, Seen, &mut VisualTestContext) {
    let (review, seen) = listed(listings, cx);
    let shown = review.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let files = cx.new(|cx| FilesTab::new(shown, cx));
        gpui::base::Root::new(files, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    if opened {
        toggle(&review, "a", cx);
    }
    (review, seen, cx)
}

/// Where the open menu drew.
pub(in crate::ui::review) fn open_menu_bounds() -> Option<gpui::Bounds<gpui::Pixels>> {
    ensemblr_ui::probe::bounds("open-menu")
}

/// Lets `page` of `a` arrive, at `offset`, and draws.
fn deliver(
    review: &gpui::Entity<ReviewState>,
    page: DirListing,
    offset: u32,
    cx: &mut VisualTestContext,
) {
    review.update(cx, |review, cx| {
        review.receive_listing(workspace_id(1), page, offset, cx);
    });
    cx.run_until_parked();
    ensemblr_ui::probe::clear();
    cx.update(|window, _| window.refresh());
    draw(cx);
}

#[gpui::test]
fn right_opens_a_closed_folder_then_enters_it_and_stops_on_a_file(cx: &mut TestAppContext) {
    let (review, seen, cx) = files_of(paged(0), false, cx);
    click("file-f00.rs", cx);
    press("up", cx);
    assert!(ring_on("file-a", cx));
    assert!(!open(&review, "a", cx));

    press("right", cx);
    assert!(open(&review, "a", cx), "→ opened the folder");
    assert!(ring_on("file-a", cx), "the keyboard stayed on the folder");

    press("right", cx);
    assert!(ring_on("file-x0.rs", cx), "→ entered the open folder");

    press("right", cx);
    assert!(ring_on("file-x0.rs", cx), "→ on a file does nothing");
    assert_eq!(paths(&seen), ["f00.rs"], "no file opened on → or ←");
}

#[gpui::test]
fn left_closes_an_open_folder_then_climbs_to_the_folder_a_row_sits_in(cx: &mut TestAppContext) {
    let (review, seen, cx) = files_of(paged(0), true, cx);
    click("file-x1.rs", cx);
    assert_eq!(paths(&seen), ["a/x1.rs"]);

    press("left", cx);
    assert!(ring_on("file-a", cx), "← on a file climbed to its folder");
    assert!(open(&review, "a", cx));

    press("left", cx);
    assert!(!open(&review, "a", cx), "← on an open folder closed it");
    assert!(ring_on("file-a", cx));

    press("left", cx);
    assert!(ring_on("file-a", cx), "← at the root does nothing");
    assert_eq!(paths(&seen), ["a/x1.rs"], "no file opened on → or ←");
}

#[gpui::test]
fn the_side_keys_with_a_modifier_or_from_elsewhere_do_nothing(cx: &mut TestAppContext) {
    let (review, seen, other, cx) = short_files_beside(cx);
    click("file-f00.rs", cx);
    press("up", cx);
    assert!(ring_on("file-a", cx));
    press("shift-right", cx);
    assert!(!open(&review, "a", cx), "shift-→ is not →");

    cx.update(|window, cx| window.focus(&other, cx));
    press("right", cx);
    assert!(!open(&review, "a", cx), "→ elsewhere left the folder shut");
    assert_eq!(paths(&seen), ["f00.rs"]);
}

#[gpui::test]
fn shift_f10_opens_the_menu_of_the_row_below_it_and_the_menu_takes_the_keyboard(
    cx: &mut TestAppContext,
) {
    let (_, seen, cx) = files_of(paged(0), true, cx);
    click("file-x0.rs", cx);
    ensemblr_ui::probe::clear();
    press("shift-f10", cx);

    let menu = open_menu_bounds().expect("the menu opened");
    let below = row("file-x0.rs").bottom_left();
    assert!(
        (menu.origin.x - below.x).abs() < gpui::px(1.)
            && (menu.origin.y - below.y).abs() < gpui::px(1.),
        "the menu opened at the row's bottom-left: {menu:?} against {below:?}"
    );

    press("down", cx);
    assert_eq!(paths(&seen), ["a/x0.rs"], "↓ went to the menu");
    press("escape", cx);
    ensemblr_ui::probe::clear();
    draw(cx);
    assert!(open_menu_bounds().is_none(), "Escape closed it");
    press("down", cx);
    assert_eq!(
        paths(&seen),
        ["a/x0.rs", "a/x1.rs"],
        "the row had the keyboard back"
    );
}

#[gpui::test]
fn shift_f10_opens_a_folders_menu_too_and_nothing_off_the_list(cx: &mut TestAppContext) {
    let (_, _, other, cx) = short_files_beside(cx);
    click("file-f00.rs", cx);
    press("up", cx);
    ensemblr_ui::probe::clear();
    press("shift-f10", cx);
    assert!(open_menu_bounds().is_some(), "a folder's menu opened");
    press("escape", cx);

    cx.update(|window, cx| window.focus(&other, cx));
    ensemblr_ui::probe::clear();
    press("shift-f10", cx);
    assert!(open_menu_bounds().is_none(), "the keyboard was elsewhere");
}

#[gpui::test]
fn shift_f10_in_changes_opens_the_files_menu_below_its_row(cx: &mut TestAppContext) {
    let (seen, cx) = super::tests::changes(cx);
    click("change-README.md", cx);
    ensemblr_ui::probe::clear();
    press("shift-f10", cx);

    let menu = open_menu_bounds().expect("the menu opened");
    let below = row("change-README.md").bottom_left();
    assert!(
        (menu.origin.x - below.x).abs() < gpui::px(1.)
            && (menu.origin.y - below.y).abs() < gpui::px(1.),
        "the menu opened at the row's bottom-left: {menu:?} against {below:?}"
    );
    press("down", cx);
    assert_eq!(paths(&seen), ["README.md"], "↓ went to the menu");
}

#[gpui::test]
fn the_more_row_is_a_stop_the_arrows_and_tab_reach_and_opens_nothing(cx: &mut TestAppContext) {
    let (_, seen, cx) = files_of(paged(3), true, cx);
    click("file-x1.rs", cx);
    press("down", cx);
    assert!(ring_on("files-more-a", cx), "↓ stopped on the More row");
    assert_eq!(paths(&seen), ["a/x1.rs"], "it opens nothing");

    press("down", cx);
    assert_eq!(paths(&seen), ["a/x1.rs", "f00.rs"], "↓ went on past it");
    press("up", cx);
    assert!(ring_on("files-more-a", cx), "↑ stopped on it going back");

    click("file-x1.rs", cx);
    press("tab", cx);
    assert!(ring_on("files-more-a", cx), "Tab reached it");
}

#[gpui::test]
fn enter_on_the_more_row_lists_the_page_and_the_keyboard_lands_on_its_first_entry(
    cx: &mut TestAppContext,
) {
    let (review, seen, cx) = files_of(paged(2), true, cx);
    click("file-x1.rs", cx);
    press("down", cx);
    enter(cx);
    deliver(&review, next_page(0), 2, cx);
    assert!(
        ensemblr_ui::probe::bounds("files-more-a").is_none(),
        "the page replaced the row"
    );
    assert!(ring_on("file-x2.rs", cx), "the keyboard landed on the page");
    assert_eq!(paths(&seen), ["a/x1.rs"], "landing opened no file");

    press("down", cx);
    assert_eq!(paths(&seen), ["a/x1.rs", "a/x3.rs"], "↓ goes on from it");
}

#[gpui::test]
fn a_page_that_leaves_more_still_hands_the_keyboard_to_its_first_entry(cx: &mut TestAppContext) {
    let (review, _, cx) = files_of(paged(4), true, cx);
    click("file-x1.rs", cx);
    press("down", cx);
    enter(cx);
    deliver(&review, next_page(2), 2, cx);
    assert!(ring_on("file-x2.rs", cx));
    assert!(
        ensemblr_ui::probe::bounds("files-more-a").is_some(),
        "the row is still there for the next page"
    );
}

#[gpui::test]
fn a_click_on_the_more_row_lists_the_page_and_leaves_the_keyboard_alone(cx: &mut TestAppContext) {
    let (review, _, cx) = files_of(paged(2), true, cx);
    click("files-more-a", cx);
    deliver(&review, next_page(0), 2, cx);
    assert!(cx.debug_bounds(RING).is_none(), "no row took the keyboard");
    assert!(
        ensemblr_ui::probe::bounds("file-x2.rs").is_some(),
        "the page shows"
    );
}
