//! The close-out's steps (plan §1.9): the card to Done, the linked issue
//! through its tracker's port, the local Base branch fast-forwarded, and
//! archive on merge, never for an agent's merge. A step that fails is
//! logged and recorded as such, and the rest still run; `ClosedOut` says
//! what happened, once.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::review::ReviewEvent;
use ensemblr_core::review::events::CloseOut;
use ensemblr_core::review::merge::{
    IssueCloseOut, LinkedIssue, MergeOrigin, UnconnectedTracker, linked_issue,
};
use ensemblr_core::review::settings;
use ensemblr_core::{BoardColumn, WorkspaceId};

use super::base_sync;
use crate::integrations::tracker::TrackerAccounts as _;
use crate::review::forge::facts;
use crate::review::records;
use crate::shared::Shared;
use crate::workspaces;

/// Closes out pull request `number` of `workspace`, merged by `origin`.
pub(super) async fn run(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    number: u64,
    origin: MergeOrigin,
) -> CloseOut {
    let facts = match facts::of(shared, workspace) {
        Ok(facts) => facts,
        Err(failure) => {
            tracing::warn!(%workspace, %failure, "couldn't close out a merge");
            return CloseOut {
                issue: IssueCloseOut::Failed,
                unconnected: None,
                base: ensemblr_core::review::merge::LocalBaseSync::Unavailable,
                archived: false,
            };
        }
    };
    if let Err(failure) = workspaces::set_column(shared, workspace, BoardColumn::Done, None) {
        tracing::warn!(%workspace, %failure, "couldn't move the merged card to Done");
    }
    let (issue, unconnected) = match linked_issue(&facts.source) {
        Some(linked) => {
            let closer = shared.review.merge.closer(&linked);
            let issue = closer.complete(shared, &linked).await;
            (issue, unconnected(shared, issue, &linked))
        }
        None => (IssueCloseOut::NoLinkedIssue, None),
    };
    let base = base_sync::run(shared, &facts).await;
    let archive = settings::archive_after_merge(&facts.layers.layers())
        && origin != MergeOrigin::Agent
        && !facts.archived;
    let archived = archive
        && match workspaces::archive(shared, workspace).await {
            Ok(_) => true,
            Err(failure) => {
                tracing::warn!(%workspace, %failure, "couldn't archive the merged Workspace");
                false
            }
        };
    let done = CloseOut {
        issue,
        unconnected,
        base: base.clone(),
        archived,
    };
    let event = ReviewEvent::ClosedOut {
        number,
        issue,
        unconnected,
        base,
        archived,
    };
    if let Err(failure) = records::record(shared, workspace, event, |_| Ok(())) {
        tracing::warn!(%workspace, %failure, "couldn't record the close-out");
    }
    tracing::info!(%workspace, number, ?origin, ?done, "closed out a merged pull request");
    done
}

/// Returns the tracker whose missing account is why closing `linked` came out
/// as `issue`: `None` unless it failed and no account in `shared` reaches it.
/// A GitHub or GitLab issue never has one, its CLI being the account.
pub(crate) fn unconnected(
    shared: &Shared,
    issue: IssueCloseOut,
    linked: &LinkedIssue,
) -> Option<UnconnectedTracker> {
    let tracker = match linked.tracker {
        Tracker::Linear(_) => UnconnectedTracker::Linear,
        Tracker::Kaneo(_) => UnconnectedTracker::Kaneo,
        _ => return None,
    };
    let reached = crate::integrations::tracker::TrackerRegistry
        .account_for(shared, &linked.tracker)
        .is_some();
    (issue == IssueCloseOut::Failed && !reached).then_some(tracker)
}
