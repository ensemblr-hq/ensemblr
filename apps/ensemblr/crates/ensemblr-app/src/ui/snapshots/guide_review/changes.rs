//! The right panel, the diff surface and the Scripts pane: menus and one
//! dialog the guides picture.

use ensemblr_client::{DiscardPreview, DiscardScope, DiscardToken};
use ensemblr_core::RepoPath;
use ensemblr_core::review::pr::PrPill;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::{NARROW, existing, guide, main_of};
use crate::ui::review::dialogs::DiscardDialog;
use crate::ui::snapshots::surface::Surface;

/// Returns this file's scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide(
            "guide-rev-open-in-submenu",
            changes_with_targets,
            Some(|d| {
                d.right_click("change-README.md");
                d.hover_item("open-menu", 5, 2);
            }),
        ),
        guide(
            "guide-rev-change-menu",
            changes_with_targets,
            Some(|d| d.right_click("change-README.md")),
        ),
        guide(
            "guide-rev-file-menu",
            files_with_targets,
            Some(|d| d.right_click("file-changes.rs")),
        ),
        guide("guide-rev-discard-one-file", discard_one, None),
        Surface {
            sizes: &NARROW,
            ..guide(
                "guide-rev-view-menu",
                |c, w, cx| existing("review-diff-unified", c, w, cx),
                Some(|d| d.click("surface-view")),
            )
        },
        guide(
            "guide-rev-diff-thread-menu",
            github_diff,
            Some(|d| {
                d.scroll_down("code-surface", 420.);
                d.right_click_below_top("code-surface", 390.);
            }),
        ),
        guide(
            "guide-rev-pr-more-menu",
            |c, w, cx| existing("review-checks-failing", c, w, cx),
            Some(|d| d.click("pr-more")),
        ),
        guide(
            "guide-rev-scripts-bottom",
            |c, w, cx| existing("repo-scripts", c, w, cx),
            Some(|d| {
                d.scroll_down("settings-pane", 2_000.);
                d.scroll_down("settings-pane", -260.);
            }),
        ),
    ]
}

/// The Changes tab over an app that found editors and a file manager, so a
/// row's menu has Open in.
fn changes_with_targets(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let _targets = existing("open-in-targets", chrome, window, cx);
    existing("review-changes", chrome, window, cx)
}

/// The All files tab over the same app, drawn with `chrome` in `window` and
/// built with `cx`. Returns the view.
fn files_with_targets(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let _targets = existing("open-in-targets", chrome, window, cx);
    existing("review-files", chrome, window, cx)
}

/// The unified diff of a Workspace whose forge is GitHub, so its thread
/// names GitHub.
fn github_diff(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let view = existing("review-diff-unified", chrome, window, cx);
    let review = main_of(&view).read(cx).review().clone();
    review.update(cx, |review, cx| {
        let checks = crate::ui::review::fixtures::checks(PrPill::Ready);
        review.receive_checks(Box::new(checks), cx);
    });
    view
}

/// The Changes tab with the question about discarding one file's changes.
fn discard_one(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let view = existing("review-changes", chrome, window, cx);
    let review = main_of(&view).read(cx).review().clone();
    let path = RepoPath::parse("README.md").unwrap_or_else(|_| panic!("README.md is a path"));
    let preview = DiscardPreview {
        tracked: 1,
        untracked: 0,
        token: DiscardToken("fixture".to_owned()),
        sessions_running: 0,
    };
    let scope = DiscardScope::Files { paths: vec![path] };
    let dialog = cx.new(|_| DiscardDialog::showing(review, scope, preview));
    let title = crate::strings::review::dialogs::discard_title(Some("README.md"));
    window.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_discard(&dialog, title, window, cx);
    });
    view
}
