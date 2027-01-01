//! The review's surfaces: the right-click menus of a Changes row, an All
//! files row and a Checks thread, the Changes source dropdown, and the
//! Merge, Discard, Reply and Delete comment dialogs opened from their
//! buttons and menus; a diff line's menu and a
//! hovered Changes row.

use ensemblr_core::review::comment::CommentAuthor;

use super::super::surface::{Driver, Surface};
use super::{dialog, on, surface};

/// How far under the source picker the menu's second row, Uncommitted, is.
const UNCOMMITTED_ROW: f32 = 49.;

/// How far under the source picker the menu's last row, Discard All
/// Uncommitted Changes…, is, under the fixture's two commits.
const DISCARD_ROW: f32 = 177.;

/// Every review surface. The diff menu is opened 60 px down because at
/// 2560x1440 the short diff leaves the middle empty, and the thread scene
/// opens the thread in place. The snapshot has no daemon, so the merge scene
/// ends on the failure and Try again at the Checks tab's top.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        surface("surface-review-change-menu", on("review-changes"), |d| {
            d.right_click("change-README.md");
        }),
        surface(
            "surface-review-folder-menu",
            on("review-changes-folders"),
            |d| {
                d.right_click("change-folder-src");
            },
        ),
        surface("surface-review-file-menu", on("review-files"), |d| {
            d.right_click("file-changes.rs");
        }),
        surface(
            "surface-review-thread-menu",
            on("review-checks-ready"),
            |d| {
                open_thread_menu(d);
            },
        ),
        surface(
            "surface-review-thread-open",
            on("review-checks-ready"),
            |d| {
                d.scroll_down("checks-list", 360.);
                let thread = your_thread();
                d.scroll_into_view(&thread, "checks-list");
                d.click(&thread);
            },
        ),
        surface("surface-review-diff-menu", on("review-diff-unified"), |d| {
            d.right_click_below_top("code-surface", 60.);
        }),
        surface("hover-review-change-row", on("review-changes"), |d| {
            d.hover("change-README.md");
        }),
        surface("surface-review-source", on("review-changes"), |d| {
            d.click("changes-source");
        }),
        surface(
            "surface-review-source-uncommitted",
            on("review-changes"),
            |d| {
                d.click("changes-source");
                d.click_below("changes-source", UNCOMMITTED_ROW);
                d.find("changes-source-uncommitted");
            },
        ),
        surface("surface-review-merge", on("review-checks-ready"), |d| {
            d.click("pr-merge");
        }),
        surface("surface-review-reply", on("review-checks-ready"), |d| {
            dialog(d, |d| {
                open_thread_menu(d);
                d.click_item("open-menu", 1, 0);
            });
            d.find("dialog-ok");
        }),
        surface(
            "surface-review-delete-comment",
            on("review-checks-ready"),
            |d| {
                dialog(d, |d| {
                    open_thread_menu(d);
                    d.click_item("open-menu", 3, 1);
                });
                d.find("dialog-ok");
            },
        ),
        surface("surface-review-discard", on("review-changes"), |d| {
            dialog(d, |d| {
                d.click("changes-source");
                d.click_below("changes-source", DISCARD_ROW);
            });
            d.find("dialog-ok");
        }),
    ]
}

/// Right-clicks a comment of the user's in the Checks tab, its list
/// scrolled first so the comments show on the smallest window.
fn open_thread_menu(d: &mut Driver<'_>) {
    d.scroll_down("checks-list", 360.);
    let thread = your_thread();
    d.scroll_into_view(&thread, "checks-list");
    d.right_click(&thread);
}

/// The probe of the user's own comment thread in the Checks tab:
/// `thread-` and their name in the language on screen, as the row probes it.
fn your_thread() -> String {
    let you = crate::strings::review::checks::author(&CommentAuthor::User, None);
    format!("thread-{you}")
}
