//! The merge dialog and its toast when the description's closing lines name
//! further issues (ADR 0300).

use ensemblr_core::Tracker;
use ensemblr_core::review::closing::{ClosingFate, ClosingIssue, ClosingIssues, ClosingReason};
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue, LocalBaseSync, MergeOutcome};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use gpui_component::WindowExt as _;

use super::dialogs::merge_changed;
use super::{data, window};
use crate::model::review::PanelTab;

/// Returns the issues `PS-n` with the fate each of `numbered` gives them, a
/// failed one because the tracker refused access.
fn issues<'a>(
    prefix: &str,
    numbered: impl IntoIterator<Item = (u32, &'a ClosingFate)>,
) -> ClosingIssues {
    ClosingIssues {
        issues: numbered
            .into_iter()
            .map(|(number, fate)| ClosingIssue {
                name: format!("{prefix}-{number}"),
                url: None,
                fate: *fate,
                reason: (*fate == ClosingFate::Failed).then_some(ClosingReason::Refused),
            })
            .collect(),
        unnamed: 0,
    }
}

/// The merge dialog of a Workspace made from a master issue, with `further`
/// named by the description's closing lines, in `chrome` and `w`, through
/// `cx`.
fn dialog(chrome: Chrome, w: &mut Window, cx: &mut App, further: ClosingIssues) -> AnyView {
    merge_changed(chrome, w, cx, Vec::new(), |preview| {
        preview.after.issue = Some(LinkedIssue {
            url: "https://linear.app/acme/issue/PS-1".to_owned(),
            tracker: Tracker::Other,
        });
        preview.after.further = further;
    })
}

/// Four further issues close and one is outside the Issue links.
pub(super) fn merge_closing(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let fates = [
        ClosingFate::Completes,
        ClosingFate::Completes,
        ClosingFate::Completes,
        ClosingFate::Completes,
        ClosingFate::OutOfScope,
    ];
    dialog(chrome, w, cx, issues("PS", (2..).zip(&fates)))
}

/// The tallest it gets: 25 issues with ten-character keys, every fate among
/// them.
pub(super) fn merge_closing_long(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let other = [
        ClosingFate::AlreadyDone,
        ClosingFate::OutOfScope,
        ClosingFate::OverLimit,
        ClosingFate::Ambiguous,
        ClosingFate::NotFound,
        ClosingFate::Failed,
    ];
    let closing = [ClosingFate::Completes; 19];
    let fates = closing.iter().chain(&other);
    dialog(chrome, w, cx, issues("WEBAPP", (101..).zip(fates)))
}

/// The toast of a merge that closed two further issues and couldn't close a
/// third.
pub(super) fn merge_closing_toast(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(data::merged()), cx);
    });
    let fates = [
        ClosingFate::Completes,
        ClosingFate::Completes,
        ClosingFate::Failed,
    ];
    let said = crate::strings::review::dialogs::merged_on(
        &MergeOutcome::Merged {
            number: 482,
            issue: IssueCloseOut::Closed,
            unconnected: None,
            further: issues("PS", (2..).zip(&fates)),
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
