//! The merge's close-out of a linked Linear issue (plan §2.5 Close-out):
//! this Machine's account for the issue's organization moves it to its
//! team's completed state, Done if there is one; one completed or
//! canceled already is left alone. It runs outside the agent policy: the
//! merge is the human's decision (0.2-ADR 0082). No account here for the
//! organization: nothing moves, and a notice says so. Accounts that can't be
//! read are a failure, not a missing account.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{IssueState, LinearAccountId, WorkflowState};
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue, UnconnectedTracker};
use ensemblr_protocol::IntegrationsNotice;
use serde_json::json;

use super::{accounts, reads};
use crate::integrations::feed;
use crate::shared::Shared;

/// Completes the linked issue through its organization's account and reports
/// the outcome.
///
/// # Errors
/// [`UnconnectedTracker::Linear`] when no account here, or only one to
/// connect again, has the issue's organization.
pub(super) async fn complete(
    shared: &Arc<Shared>,
    issue: &LinkedIssue,
) -> Result<IssueCloseOut, UnconnectedTracker> {
    let Tracker::Linear(reference) = &issue.tracker else {
        return Ok(IssueCloseOut::Failed);
    };
    let found = match accounts::try_by_organization(shared, &reference.organization) {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Linear accounts, so the linked issue stays open");
            return Ok(IssueCloseOut::Failed);
        }
    };
    let Some(account) = found
        .filter(|account| !account.reconnect)
        .map(|account| account.id)
    else {
        tracing::info!(organization = %reference.organization, "the linked issue's organization isn't connected here");
        feed::notice(
            shared,
            None,
            IntegrationsNotice::LinearCloseOutSkipped {
                organization: reference.organization.clone(),
            },
        );
        return Err(UnconnectedTracker::Linear);
    };
    Ok(close(shared, account, reference.issue.as_str()).await)
}

/// Moves the issue `id` to its team's completed state as `account` in
/// `shared`, and returns the outcome. The log says why one fails.
async fn close(shared: &Arc<Shared>, account: LinearAccountId, id: &str) -> IssueCloseOut {
    let found = match reads::lookup(shared, account, id).await {
        Ok(found) => found,
        Err(problem) => {
            tracing::warn!(?problem, "couldn't read the linked Linear issue");
            return IssueCloseOut::Failed;
        }
    };
    if super::mapping::of_linear(&found.state.kind).is_some_and(IssueState::is_terminal) {
        return IssueCloseOut::AlreadyDone;
    }
    let tables = match reads::tables(shared, account).await {
        Ok(tables) => tables,
        Err(problem) => {
            tracing::warn!(?problem, "couldn't read the linked issue's team");
            return IssueCloseOut::Failed;
        }
    };
    let states: Vec<WorkflowState> = tables
        .teams
        .nodes
        .iter()
        .filter(|team| team.id == found.team.id)
        .flat_map(|team| team.states.nodes.iter())
        .map(|state| WorkflowState {
            id: state.id.clone(),
            name: state.name.clone(),
            kind: state.kind.clone(),
            position: state.position,
        })
        .collect();
    let Some(done) = super::mapping::completed_state(&states) else {
        tracing::warn!("the linked issue's team has no completed state");
        return IssueCloseOut::Failed;
    };
    match reads::write(shared, account, &found.id, json!({"stateId": done.id})).await {
        Ok(_) => IssueCloseOut::Closed,
        Err(problem) => {
            tracing::warn!(?problem, "couldn't complete the linked Linear issue");
            IssueCloseOut::Failed
        }
    }
}
