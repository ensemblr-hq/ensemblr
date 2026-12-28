//! Builder C's scenes (plan §3.5): the right panel's four tabs (Agents with
//! an Orchestrator's delegation tree, a closed Leaf in it, and with none,
//! All files with folders open, Changes flat and by folder with every status and the
//! Conflicts group, Checks running, failing, ready, ready with work not
//! yet on the pull request, merged, refresh-failed,
//! with no pull request, with gh missing and while an agent works), a
//! missing worktree's banner,
//! the diff unified and split with
//! threads, a composer and a resolved thread, File mode, the Markdown
//! preview with its frontmatter and the Outside workspace badge, a pasted
//! picture taller than the surface, shrunk to fit, the merge
//! dialog with and without blockers, the discard dialog, the conflict
//! view, Go to File and the empty Changes tab, at every size, light and
//! dark, in both chromes, from fixture data alone. `panel_widths` holds the
//! panel at set widths.
//!
//! The diff, Markdown and conflict scenes show their code surface in a
//! preview tab of the chat tab strip, as Open Diff does (phase 10's
//! integration).

use ensemblr_core::review::merge::{Blocker, SquashOption};
use ensemblr_core::review::pr::PrPill;
use ensemblr_ui::title_bar::Chrome;
use gpui::{App, AppContext as _, Entity, Window};

pub(super) mod activity;
pub(super) mod agents;
mod closing;
mod code;
mod dialogs;
pub(super) mod guide_menus;
pub(super) mod panel_widths;
mod panels;

use self::agents::{
    agent_id, agents, agents_closed, agents_empty, agents_worktree_one, agents_worktrees,
    agents_worktrees_app, agents_worktrees_window, changes_worktree_picker, files_worktree_picker,
};
use self::closing::{merge_closing, merge_closing_long, merge_closing_toast};
pub(super) use self::code::conflict;
use self::code::{diff_split, diff_toggles, diff_unified, diff_whole, markdown, picture};
use self::dialogs::{
    discard, discard_pending, go_to_file, go_to_file_no_match, merge, merge_gitlab,
    merge_gitlab_queued, merge_preparing, merge_unconnected_kaneo, merge_unconnected_linear,
};
use self::panels::{
    agents_working, changes, changes_empty, changes_folders, checks, files, files_empty,
    files_empty_folder, files_icons, loading, missing_worktree,
};
use super::{Chromes, Scene, fixtures, scene};
use crate::model::layout;
use crate::model::review::PanelTab;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::review::ReviewState;
use crate::ui::main_window::MainWindow;
use crate::ui::review::fixtures as data;

/// The review scenes for GitLab merge requests.
fn gitlab_scenes() -> Vec<Scene> {
    vec![
        scene("review-gitlab-checks-ready", |c, w, cx| {
            checks(c, w, cx, data::gitlab_checks(PrPill::Ready))
        }),
        scene("review-gitlab-checks-running", |c, w, cx| {
            checks(c, w, cx, data::gitlab_checks(PrPill::Checking))
        }),
        scene("review-gitlab-checks-failing", |c, w, cx| {
            checks(c, w, cx, data::gitlab_checks(PrPill::Failing))
        }),
        scene("review-gitlab-checks-warning-manual", |c, w, cx| {
            checks(c, w, cx, data::gitlab_warning_and_manual())
        }),
        scene("review-gitlab-checks-unknown-approvals", |c, w, cx| {
            checks(c, w, cx, data::gitlab_unknown_approvals())
        }),
        scene("review-gitlab-checks-awaiting-head", |c, w, cx| {
            checks(c, w, cx, data::gitlab_awaiting_head())
        }),
        scene("review-gitlab-checks-glab-missing", |c, w, cx| {
            checks(c, w, cx, data::glab_missing())
        }),
        scene("review-gitlab-checks-glab-signed-out", |c, w, cx| {
            checks(c, w, cx, data::glab_signed_out())
        }),
        scene("pr-merge-gitlab-squash-default", |c, w, cx| {
            merge_gitlab(c, w, cx, SquashOption::DefaultOn, Vec::new())
        }),
        scene("pr-merge-gitlab-squash-always", |c, w, cx| {
            merge_gitlab(c, w, cx, SquashOption::Always, Vec::new())
        }),
        scene("pr-merge-gitlab-squash-never", |c, w, cx| {
            merge_gitlab(c, w, cx, SquashOption::Never, Vec::new())
        }),
        scene("pr-merge-gitlab-blocked", |c, w, cx| {
            merge_gitlab(
                c,
                w,
                cx,
                SquashOption::DefaultOff,
                vec![Blocker::ChecksFailing {
                    names: vec!["unit".to_owned(), "e2e".to_owned()],
                }],
            )
        }),
        scene("pr-merge-gitlab-queued", merge_gitlab_queued),
    ]
}

/// Every review scene.
pub(super) fn scenes() -> Vec<Scene> {
    let mut scenes = vec![
        scene("review-agents", agents),
        scene("review-agents-closed", agents_closed),
        scene("review-agents-empty", agents_empty),
        scene("agents-worktrees", agents_worktrees),
        scene("agents-worktree-one", agents_worktree_one),
        scene("changes-worktree-picker", changes_worktree_picker),
        scene("files-worktree-picker", files_worktree_picker),
        scene("review-files", files),
        scene("review-files-empty-folder", files_empty_folder),
        scene("review-files-icons", files_icons),
        scene("review-files-empty", files_empty),
        scene("review-files-loading", |c, w, cx| {
            loading(PanelTab::AllFiles, c, w, cx)
        }),
        scene("review-changes", changes),
        scene("review-changes-folders", changes_folders),
        scene("review-changes-empty", changes_empty),
        scene("review-changes-loading", |c, w, cx| {
            loading(PanelTab::Changes, c, w, cx)
        }),
        scene("review-checks-loading", |c, w, cx| {
            loading(PanelTab::Checks, c, w, cx)
        }),
        scene("review-checks-no-forge", |c, w, cx| {
            let git = data::checks(PrPill::Ready).git;
            let view = ensemblr_client::ChecksView::default();
            checks(c, w, cx, ensemblr_client::ChecksView { git, ..view })
        }),
        scene("review-checks-running", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Checking))
        }),
        scene("review-checks-failing", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Failing))
        }),
        scene("review-checks-ready", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Ready))
        }),
        scene("review-checks-unshipped", |c, w, cx| {
            checks(c, w, cx, data::unshipped())
        }),
        scene("review-checks-merged", |c, w, cx| {
            checks(c, w, cx, data::merged())
        }),
        scene("review-checks-draft", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Draft))
        }),
        scene("review-checks-closed", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Closed))
        }),
        scene("review-checks-agents-working", agents_working),
        scene("review-missing-worktree", missing_worktree),
        scene("review-checks-refresh-failed", |c, w, cx| {
            checks(c, w, cx, data::refresh_failed())
        }),
        scene("review-checks-no-pr", |c, w, cx| {
            checks(c, w, cx, data::no_pr())
        }),
        scene("review-checks-gh-missing", |c, w, cx| {
            checks(c, w, cx, data::gh_missing())
        }),
        scene("review-diff-unified", diff_unified),
        scene("review-diff-split", diff_split),
        scene("review-diff-whole", diff_whole),
        scene("review-diff-toggles-off", |c, w, cx| {
            diff_toggles(c, w, cx, false)
        }),
        scene("review-diff-toggles-on", |c, w, cx| {
            diff_toggles(c, w, cx, true)
        }),
        scene("review-markdown", markdown),
        scene("review-picture", picture),
        scene("review-conflict", conflict),
        scene("review-merge", |c, w, cx| merge(c, w, cx, Vec::new())),
        scene("review-merge-preparing", merge_preparing),
        scene("review-merge-issue-linear", merge_unconnected_linear),
        scene("review-merge-issue-kaneo", merge_unconnected_kaneo),
        scene("review-merge-closing", merge_closing),
        scene("review-merge-closing-long", merge_closing_long),
        scene("review-merge-closing-toast", merge_closing_toast),
        scene("review-merge-blocked", |c, w, cx| {
            merge(
                c,
                w,
                cx,
                vec![Blocker::ChecksFailing {
                    names: vec!["test (linux)".to_owned(), "bench".to_owned()],
                }],
            )
        }),
        scene("review-discard", discard),
        scene("review-discard-pending", discard_pending),
        scene("review-go-to-file", go_to_file),
        scene("review-go-to-file-no-match", go_to_file_no_match),
    ];
    scenes.extend(gitlab_scenes());
    scenes.extend(panel_widths::scenes());
    scenes
}

/// Whether the sidebar and the right panel both fit at this width: below
/// that, the scenes hide the sidebar so the panel shows (DL §3.1).
fn both_fit(window: &Window) -> bool {
    layout::both_fit(
        window.viewport_size().width.as_f32(),
        crate::state::layout::SIDEBAR_WIDTH,
    )
}

/// The crowded Main window with the right panel open on `tab`, its review
/// fed from the fixtures.
fn window(
    chrome: Chrome,
    panel: bool,
    tab: PanelTab,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<MainWindow>, Entity<ReviewState>) {
    window_of(fixtures::crowded(), chrome, panel, tab, window, cx)
}

/// [`window`] over `app`.
pub(super) fn window_of(
    app: AppState,
    chrome: Chrome,
    panel: bool,
    tab: PanelTab,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<MainWindow>, Entity<ReviewState>) {
    let (main, review) = unfed(app, chrome, panel, tab, window, cx);
    let workspace = workspace_id(fixtures::SELECTED);
    review.update(cx, |review, cx| {
        review.receive_changes(data::changes(), cx);
        review.receive_review(Box::new(data::review()), cx);
        review.receive_commits(data::commits(), cx);
        for listing in data::listings() {
            review.receive_listing(workspace, listing, 0, cx);
        }
    });
    (main, review)
}

/// [`window_of`] before the daemon has answered: All files, Changes and
/// Checks still load.
fn unfed(
    app: AppState,
    chrome: Chrome,
    panel: bool,
    tab: PanelTab,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<MainWindow>, Entity<ReviewState>) {
    let app = cx.new(|_| app);
    let fits = both_fit(window);
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.open.right_panel = panel;
                saved.open.sidebar = !panel || fits;
            },
            cx,
        );
    });
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let review = main.read(cx).review().clone();
    let workspace = workspace_id(fixtures::SELECTED);
    review.update(cx, |review, cx| {
        review.update_view(workspace, |view| view.tab = tab, cx);
    });
    (main, review)
}
