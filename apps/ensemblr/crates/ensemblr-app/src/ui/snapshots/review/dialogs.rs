//! The merge and discard dialogs and Go to File.

use ensemblr_client::{DiscardPreview, DiscardScope, DiscardToken, FileMatch, IndexState};
use ensemblr_core::review::closing::ClosingIssues;
use ensemblr_core::review::merge::{
    Blocker, GitlabMergePolicy, MergePreview, ProjectMergeMethod, SquashOption,
};
use ensemblr_core::review::merge::{IssueCloseOut, LocalBaseSync, UnconnectedTracker};
use ensemblr_core::review::pr::PrPill;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use gpui_component::WindowExt as _;

use super::{data, window};
use crate::model::review::PanelTab;
use crate::ui::review::dialogs::{DiscardDialog, MergeDialog};
use crate::ui::review::file_search::FileSearch;

/// The merge dialog over the Checks tab, with `blockers` standing in the way.
pub(super) fn merge(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    blockers: Vec<Blocker>,
) -> AnyView {
    merge_changed(chrome, w, cx, blockers, |_| {})
}

/// Returns the scene of [`merge`] with `blockers`, in `chrome` and `w` through
/// `cx`, with what `change` makes of the preview.
///
/// The dialog counts the checks the panel behind it lists, and opens as the
/// app opens it, once the window's root exists to hold it.
pub(super) fn merge_changed(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    blockers: Vec<Blocker>,
    change: impl FnOnce(&mut MergePreview),
) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    let pill = if blockers.is_empty() {
        PrPill::Ready
    } else {
        PrPill::Failing
    };
    let checks = data::checks(pill);
    let mut preview = crate::model::review::merge::testing::preview(blockers);
    if let Some(pr) = &checks.pr {
        preview.checks.clone_from(&pr.checks);
    }
    change(&mut preview);
    review.update(cx, |review, cx| review.receive_checks(Box::new(checks), cx));
    let dialog = cx.new(|_| MergeDialog::showing(review, preview));
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_merge(&dialog, window, cx);
    });
    main.into()
}

/// The merge dialog of a GitLab merge request, its project's squash
/// setting `squash`: no override, however the checks stand.
pub(super) fn merge_gitlab(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    squash: SquashOption,
    blockers: Vec<Blocker>,
) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    let pill = if blockers.is_empty() {
        PrPill::Ready
    } else {
        PrPill::Failing
    };
    let checks = data::gitlab_checks(pill);
    let policy = GitlabMergePolicy {
        method: ProjectMergeMethod::FastForward,
        squash,
    };
    let mut preview = crate::model::review::merge::testing::gitlab_preview(blockers, policy);
    if let Some(pr) = &checks.pr {
        preview.checks.clone_from(&pr.checks);
    }
    review.update(cx, |review, cx| review.receive_checks(Box::new(checks), cx));
    let dialog = cx.new(|_| MergeDialog::showing(review, preview));
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_merge(&dialog, window, cx);
    });
    main.into()
}

/// The toast a merge request queued for a merge train leaves.
pub(super) fn merge_gitlab_queued(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(data::gitlab_checks(PrPill::Ready)), cx);
    });
    let said = crate::strings::review::dialogs::merged_on(
        &ensemblr_core::review::merge::MergeOutcome::Queued { number: 482 },
        Some(ensemblr_core::forge::Forge::Gitlab),
    );
    w.defer(cx, move |window, cx| {
        window.push_notification(
            gpui_component::notification::Notification::success(said),
            cx,
        );
    });
    main.into()
}

/// The toast of a merge whose linked Linear issue stayed open for want of a
/// connected account.
pub(super) fn merge_unconnected_linear(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    merge_unconnected(chrome, w, cx, UnconnectedTracker::Linear)
}

/// [`merge_unconnected_linear`] for a Kaneo issue.
pub(super) fn merge_unconnected_kaneo(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    merge_unconnected(chrome, w, cx, UnconnectedTracker::Kaneo)
}

/// The toast of a merge whose issue of `tracker` stayed open, over the Checks
/// tab. In `chrome` and `w`, through `cx`.
fn merge_unconnected(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    tracker: UnconnectedTracker,
) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(data::merged()), cx);
    });
    let said = crate::strings::review::dialogs::merged_on(
        &ensemblr_core::review::merge::MergeOutcome::Merged {
            number: 482,
            issue: IssueCloseOut::Failed,
            unconnected: Some(tracker),
            further: ClosingIssues::default(),
            base: LocalBaseSync::FastForwarded,
            archived: false,
        },
        None,
    );
    w.defer(cx, move |window, cx| {
        window.push_notification(
            gpui_component::notification::Notification::success(said),
            cx,
        );
    });
    main.into()
}

/// The merge dialog while GitHub is asked: the summary's layout, with
/// bars where its answers go.
pub(super) fn merge_preparing(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(data::checks(PrPill::Ready)), cx);
    });
    let dialog = cx.new(|_| MergeDialog::preparing(review));
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_merge(&dialog, window, cx);
    });
    main.into()
}

/// The discard dialog over the Changes tab.
pub(super) fn discard(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    let preview = DiscardPreview {
        tracked: 3,
        untracked: 1,
        token: DiscardToken("fixture".to_owned()),
        sessions_running: 1,
    };
    let dialog = cx.new(|_| DiscardDialog::showing(review, DiscardScope::AllUncommitted, preview));
    let title = crate::strings::review::dialogs::discard_title(None);
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_discard(&dialog, title, window, cx);
    });
    main.into()
}

/// The discard dialog before the daemon answered what would go.
pub(super) fn discard_pending(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    let dialog = cx.new(|_| DiscardDialog::asking(review, DiscardScope::AllUncommitted));
    let title = crate::strings::review::dialogs::discard_title(None);
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_discard(&dialog, title, window, cx);
    });
    main.into()
}

/// Go to File with a query that matches four files.
pub(super) fn go_to_file(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let found = |path: &str, positions: Vec<u32>| FileMatch {
        path: path.into(),
        dir: false,
        positions,
    };
    let matches = vec![
        found("src/state/review.rs", vec![10, 11, 12, 13, 14, 15]),
        found("src/ui/review/changes.rs", vec![7, 8, 9, 10, 11, 12]),
        found("src/ui/review/code_surface.rs", vec![7, 8, 9, 10, 11, 12]),
        found(
            "docs/plan/phase-10-review-and-prs.md",
            vec![19, 20, 21, 22, 23, 24],
        ),
    ];
    searching("review", matches, chrome, w, cx)
}

/// Go to File with a query nothing in the worktree matches.
pub(super) fn go_to_file_no_match(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    searching("qxz", Vec::new(), chrome, w, cx)
}

/// Go to File open over the review, `query` typed and `matches` found.
pub(super) fn searching(
    query: &'static str,
    matches: Vec<FileMatch>,
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    w.defer(cx, move |window, cx| {
        let search = cx.new(|cx| FileSearch::new(review, window, cx));
        search.update(cx, |search, cx| {
            search
                .input()
                .update(cx, |input, cx| input.set_value(query, window, cx));
            search.receive(matches, IndexState::Ready, cx);
        });
        crate::ui::review::file_search::show(&search, window, cx);
    });
    main.into()
}
