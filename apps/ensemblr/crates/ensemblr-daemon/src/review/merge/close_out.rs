//! The close-out's steps (plan §1.9): the card to Done, the linked issue
//! through its tracker's port, the local Base branch fast-forwarded, and
//! archive on merge, never for an agent's merge. A step that fails is
//! logged and recorded as such, and the rest still run; `ClosedOut` says
//! what happened, once.

use std::sync::Arc;

use ensemblr_core::review::ReviewEvent;
use ensemblr_core::review::closing::ClosingIssues;
use ensemblr_core::review::events::CloseOut;
use ensemblr_core::review::merge::{IssueCloseOut, MergeOrigin, linked_issue};
use ensemblr_core::review::settings;
use ensemblr_core::{BoardColumn, WorkspaceId};

use super::base_sync;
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
                further: ClosingIssues::default(),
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
            match closer.complete(shared, &linked).await {
                Ok(issue) => (issue, None),
                Err(tracker) => (IssueCloseOut::Failed, Some(tracker)),
            }
        }
        None => (IssueCloseOut::NoLinkedIssue, None),
    };
    let further = ClosingIssues::default();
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
        further: further.clone(),
        base: base.clone(),
        archived,
    };
    let event = ReviewEvent::ClosedOut {
        number,
        issue,
        unconnected,
        further,
        base,
        archived,
    };
    if let Err(failure) = records::record(shared, workspace, event, |_| Ok(())) {
        tracing::warn!(%workspace, %failure, "couldn't record the close-out");
    }
    tracing::info!(%workspace, number, ?origin, ?done, "closed out a merged pull request");
    done
}
