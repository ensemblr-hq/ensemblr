//! The review's surfaces: the right-click menus of a Changes row, an All
//! files row and a Checks thread, the Changes source dropdown, and the
//! Merge, Discard, Reply and Delete comment dialogs opened from their
//! buttons and menus; a diff line's menu and a
//! hovered Changes row.

use ensemblr_core::review::comment::CommentAuthor;

use super::super::surface::{Driver, Surface};
use super::{dialog, on, surface};

/// Every review surface.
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
                // A thread opens in place to its whole body and its actions.
                d.scroll_down("checks-list", 360.);
                let thread = your_thread();
                d.scroll_into_view(&thread, "checks-list");
                d.click(&thread);
            },
        ),
        surface("surface-review-diff-menu", on("review-diff-unified"), |d| {
            // On a line: at 2560x1440 the short diff leaves the middle empty.
            d.right_click_below_top("code-surface", 60.);
        }),
        surface("hover-review-change-row", on("review-changes"), |d| {
            // The selected row keeps its fill under the pointer.
            d.hover("change-README.md");
        }),
        surface("surface-review-source", on("review-changes"), |d| {
            d.click("changes-source");
        }),
        surface("surface-review-source-chip", on("review-changes"), |d| {
            // Uncommitted changes, the menu's second row: the ⋮ turns into
            // a chip that goes back to All changes.
            d.click("changes-source");
            d.click_below("changes-source", 49.);
            d.find("changes-source-uncommitted");
        }),
        // The snapshot has no daemon, so the summary can't be made: the
        // dialog closes and the reason shows at the Checks tab's top with
        // Try again.
        surface("surface-review-merge", on("review-checks-ready"), |d| {
            d.click("pr-merge");
        }),
        surface("surface-review-reply", on("review-checks-ready"), |d| {
            dialog(d, |d| {
                open_thread_menu(d);
                // Add to Chat, Reply, Resolve | Delete Comment.
                d.click_item("open-menu", 1, 0);
            });
            d.find("reply-send");
        }),
        surface(
            "surface-review-delete-comment",
            on("review-checks-ready"),
            |d| {
                dialog(d, |d| {
                    open_thread_menu(d);
                    d.click_item("open-menu", 3, 1);
                });
                d.find("delete-comment");
            },
        ),
        surface("surface-review-discard", on("review-changes"), |d| {
            dialog(d, |d| {
                d.click("changes-source");
                // All changes, Uncommitted | Commits, two commits |
                // Discard All Uncommitted Changes…, opening under the
                // strip's ⋮.
                d.click_below("changes-source", 177.);
            });
            d.find("discard-dialog");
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
