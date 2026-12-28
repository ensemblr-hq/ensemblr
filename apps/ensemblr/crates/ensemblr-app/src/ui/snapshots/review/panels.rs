//! The All files, Changes and Checks tab scenes.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::{data, fixtures, unfed, window, window_of};
use crate::model::review::PanelTab;
use crate::model::review::changes::Grouping;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use ensemblr_core::review::pr::PrPill;

/// The All files tab with `src` and `src/ui` open.
pub(super) fn files(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::AllFiles, w, cx);
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        review.update_view(
            workspace,
            |view| {
                for dir in ["src", "src/ui"] {
                    if let Ok(dir) = ensemblr_core::RepoPath::parse(dir) {
                        view.tree.toggle(&dir);
                    }
                }
            },
            cx,
        );
    });
    main.into()
}

/// All files of a worktree that holds nothing.
pub(super) fn files_empty(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::AllFiles, w, cx);
    review.update(cx, |review, cx| {
        let listing = ensemblr_client::DirListing {
            dir: None,
            entries: Vec::new(),
            more: 0,
        };
        review.receive_listing(workspace_id(fixtures::SELECTED), listing, 0, cx);
    });
    main.into()
}

/// The panel on `tab` before the daemon has answered.
pub(super) fn loading(tab: PanelTab, chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, _) = unfed(fixtures::crowded(), chrome, true, tab, w, cx);
    main.into()
}

/// All files with `src` open and `src/ui` open and empty.
pub(super) fn files_empty_folder(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::AllFiles, w, cx);
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        let Ok(empty) = ensemblr_core::RepoPath::parse("src/ui") else {
            return;
        };
        let listing = ensemblr_client::DirListing {
            dir: Some(empty.clone()),
            entries: Vec::new(),
            more: 0,
        };
        review.receive_listing(workspace, listing, 0, cx);
        review.update_view(
            workspace,
            |view| {
                if let Ok(src) = ensemblr_core::RepoPath::parse("src") {
                    view.tree.toggle(&src);
                }
                view.tree.toggle(&empty);
            },
            cx,
        );
    });
    main.into()
}

/// All files with a root of every kind of file the icons tell apart.
pub(super) fn files_icons(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::AllFiles, w, cx);
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        for listing in data::mixed_listings() {
            review.receive_listing(workspace, listing, 0, cx);
        }
        review.update_view(
            workspace,
            |view| {
                for dir in [".github", "src"] {
                    if let Ok(dir) = ensemblr_core::RepoPath::parse(dir) {
                        view.tree.toggle(&dir);
                    }
                }
            },
            cx,
        );
    });
    main.into()
}

/// The Changes tab, flat.
pub(super) fn changes(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    window(chrome, true, PanelTab::Changes, w, cx).0.into()
}

/// The Changes tab grouped by folder, with a path too long for the panel.
pub(super) fn changes_folders(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    // A compact chain too long for the panel, to show it gives up its start.
    let mut list = data::quiet_changes();
    list.files
        .push(crate::model::review::changes::testing::file(
            "apps/ensemblr/crates/ensemblr-app/src/ui/chat/composer/toolbar.rs",
            ensemblr_core::review::ChangeStatus::Modified,
            29,
            20,
        ));
    review.update(cx, |review, cx| {
        review.receive_changes(list, cx);
        review.update_view(
            workspace_id(fixtures::SELECTED),
            |view| view.grouping = Grouping::Folders,
            cx,
        );
    });
    main.into()
}

/// The Changes tab with nothing changed.
pub(super) fn changes_empty(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    review.update(cx, |review, cx| {
        review.receive_changes(data::no_changes(), cx);
    });
    main.into()
}

/// The Checks tab over `checks`, no agent at work in the Workspace, so
/// the title band's PR band shows its buttons.
pub(super) fn checks(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    checks: ensemblr_client::ChecksView,
) -> AnyView {
    checks_in(fixtures::idle_selected(), chrome, w, cx, checks)
}

/// A ready PR while the Workspace's agent works: a spinner holds the PR
/// band's action.
pub(super) fn agents_working(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    checks_in(
        fixtures::crowded(),
        chrome,
        w,
        cx,
        data::checks(PrPill::Ready),
    )
}

/// The Checks tab of `app`'s selected Workspace over `checks`.
pub(super) fn checks_in(
    app: AppState,
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    checks: ensemblr_client::ChecksView,
) -> AnyView {
    let (main, review) = window_of(app, chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_changes(data::quiet_changes(), cx);
        review.receive_checks(Box::new(checks), cx);
    });
    main.into()
}

/// The selected Workspace's worktree gone: the banner over the chat tabs,
/// the hairline under it, and its pull request's band still in the title
/// band.
pub(super) fn missing_worktree(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    checks_in(
        fixtures::missing_worktree(),
        chrome,
        w,
        cx,
        data::checks(PrPill::Checking),
    )
}
