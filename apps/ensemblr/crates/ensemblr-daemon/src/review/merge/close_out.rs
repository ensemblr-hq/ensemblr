//! The close-out's steps (plan §1.9): the card to Done, the linked issue
//! through its tracker's port, the further issues the description's closing
//! lines name (ADR 0300), the local Base branch fast-forwarded, the automations
//! it now declares read, and archive on merge, never for an agent's merge. A step that fails is logged and
//! recorded as such, and the rest still run; `ClosedOut` says what happened,
//! once.

use std::sync::Arc;

use ensemblr_core::BoardColumn;
use ensemblr_core::WorkspaceId;
use ensemblr_core::review::ReviewEvent;
use ensemblr_core::review::closing::ClosingIssues;
use ensemblr_core::review::events::CloseOut;
use ensemblr_core::review::merge::{
    IssueCloseOut, LocalBaseSync, MergeOrigin, UnconnectedTracker, linked_issue,
};
use ensemblr_core::review::settings;
use tokio::time::Instant;

use super::{base_sync, closing_scope};
use crate::integrations::closing;
use crate::review::forge::facts;
use crate::review::records;
use crate::shared::Shared;
use crate::workspaces;

/// Closes out pull request `number` of `workspace` in `shared`, merged by
/// `origin`. `description` is the pull request's own, from the forge read
/// that saw the merge. Returns what it did, as recorded.
pub(super) async fn run(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    number: u64,
    origin: MergeOrigin,
    description: String,
) -> CloseOut {
    let facts = match facts::of(shared, workspace) {
        Ok(facts) => facts,
        Err(failure) => {
            tracing::warn!(%workspace, %failure, "couldn't close out a merge");
            return super::unfinished();
        }
    };
    if let Err(failure) = workspaces::set_column(shared, workspace, BoardColumn::Done, None) {
        tracing::warn!(%workspace, %failure, "couldn't move the merged card to Done");
    }
    let (issue, unconnected) = close_linked(shared, &facts).await;
    let further = close_further(shared, &facts, &description).await;
    let base = base_sync::run(shared, &facts).await;
    crate::automation::fetch::follow_base(shared, facts.project, base == LocalBaseSync::Disabled);
    let done = CloseOut {
        issue,
        unconnected,
        further,
        base,
        archived: archive(shared, &facts, origin).await,
    };
    record(shared, workspace, number, &done);
    tracing::info!(%workspace, number, ?origin, ?done, "closed out a merged pull request");
    done
}

/// Completes the issue the Workspace of `facts` came from, and returns what
/// became of it, with the tracker whose missing account left it open.
async fn close_linked(
    shared: &Arc<Shared>,
    facts: &facts::Facts,
) -> (IssueCloseOut, Option<UnconnectedTracker>) {
    let Some(linked) = linked_issue(&facts.source) else {
        return (IssueCloseOut::NoLinkedIssue, None);
    };
    let closer = shared.review.merge.closer(&linked);
    match closer.complete(shared, &linked).await {
        Ok(issue) => (issue, None),
        Err(tracker) => (IssueCloseOut::Failed, Some(tracker)),
    }
}

/// Completes the issues `description`'s closing lines name, as far as the
/// Workspace of `facts` may, and returns what became of each.
async fn close_further(
    shared: &Arc<Shared>,
    facts: &facts::Facts,
    description: &str,
) -> ClosingIssues {
    let deadline = Instant::now() + closing::CLOSE_PATIENCE;
    let plan = closing::plan(shared, &closing_scope(facts), description, deadline).await;
    closing::close(shared, plan, deadline).await
}

/// Archives the Workspace of `facts` when `archive_after_merge` says so and
/// `origin` isn't an agent's merge. Returns whether it did.
async fn archive(shared: &Arc<Shared>, facts: &facts::Facts, origin: MergeOrigin) -> bool {
    let wanted = settings::archive_after_merge(&facts.layers.layers())
        && origin != MergeOrigin::Agent
        && !facts.archived;
    wanted
        && match workspaces::archive(shared, facts.workspace).await {
            Ok(_) => true,
            Err(failure) => {
                let workspace = facts.workspace;
                tracing::warn!(%workspace, %failure, "couldn't archive the merged Workspace");
                false
            }
        }
}

/// Records `done` as the close-out of pull request `number` of `workspace`.
fn record(shared: &Arc<Shared>, workspace: WorkspaceId, number: u64, done: &CloseOut) {
    let CloseOut {
        issue,
        unconnected,
        further,
        base,
        archived,
    } = done.clone();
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
}
