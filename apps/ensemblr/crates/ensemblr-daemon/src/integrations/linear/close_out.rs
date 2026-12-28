//! The merge's close-out of a linked Linear issue (plan §2.5 Close-out):
//! this Machine's account for the issue's organization moves it to its
//! team's completed state, Done if there is one; one completed or
//! canceled already is left alone. It runs outside the agent policy: the
//! merge is the human's decision (0.2-ADR 0082). No account here for the
//! organization: nothing moves, and a notice says so. Accounts that can't be
//! read are a failure, not a missing account.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{IssueState, LinearAccountId, LinearIssueRef, WorkflowState};
use ensemblr_core::review::closing::ClosingReason;
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue, UnconnectedTracker};
use ensemblr_protocol::IntegrationsNotice;
use serde_json::json;

use super::problem::Problem;
use super::{accounts, reads};
use crate::integrations::closing::reason_of;
use crate::integrations::feed;
use crate::shared::Shared;

/// Completes the linked issue through its organization's account and reports
/// the outcome.
///
/// # Errors
///
/// [`UnconnectedTracker::Linear`] when no account here, or only one to
/// connect again, has the issue's organization.
pub(super) async fn complete(
    shared: &Arc<Shared>,
    issue: &LinkedIssue,
) -> Result<IssueCloseOut, UnconnectedTracker> {
    let Tracker::Linear(reference) = &issue.tracker else {
        return Ok(IssueCloseOut::Failed);
    };
    match account_of(shared, reference) {
        Ok(account) => Ok(close(shared, account, reference.issue.as_str())
            .await
            .unwrap_or(IssueCloseOut::Failed)),
        Err(ClosingReason::Unknown) => Ok(IssueCloseOut::Failed),
        Err(_) => {
            feed::notice(
                shared,
                None,
                IntegrationsNotice::LinearCloseOutSkipped {
                    organization: reference.organization.clone(),
                },
            );
            Err(UnconnectedTracker::Linear)
        }
    }
}

/// Completes `issue`, which a closing line names, as [`complete`] does.
///
/// # Errors
///
/// Why it stays open.
pub(super) async fn finish(
    shared: &Arc<Shared>,
    issue: &LinkedIssue,
) -> Result<IssueCloseOut, ClosingReason> {
    let Tracker::Linear(reference) = &issue.tracker else {
        return Err(ClosingReason::Unknown);
    };
    let account = account_of(shared, reference)?;
    close(shared, account, reference.issue.as_str()).await
}

/// Returns the account of `shared` that writes to `reference`'s organization.
///
/// # Errors
///
/// [`ClosingReason::NotConnected`] with none here,
/// [`ClosingReason::SignInAgain`] with one to connect again, and
/// [`ClosingReason::Unknown`] when the accounts can't be read.
fn account_of(
    shared: &Shared,
    reference: &LinearIssueRef,
) -> Result<LinearAccountId, ClosingReason> {
    let found =
        accounts::try_by_organization(shared, &reference.organization).map_err(|error| {
            tracing::warn!(%error, "couldn't read the Linear accounts, so an issue stays open");
            ClosingReason::Unknown
        })?;
    match found {
        Some(account) if !account.reconnect => Ok(account.id),
        found => {
            tracing::warn!(organization = %reference.organization, "an issue's organization isn't connected here");
            Err(found.map_or(ClosingReason::NotConnected, |_| ClosingReason::SignInAgain))
        }
    }
}

/// Moves the issue `id` to its team's completed state as `account` in
/// `shared`, and returns the outcome.
///
/// # Errors
///
/// Why it stays open; the log says what failed.
async fn close(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    id: &str,
) -> Result<IssueCloseOut, ClosingReason> {
    let failed = |problem: Problem, what: &str| {
        tracing::warn!(?problem, "couldn't {what}");
        reason_of(&problem.failure(account, id))
    };
    let found = reads::lookup(shared, account, id)
        .await
        .map_err(|problem| failed(problem, "read a Linear issue to complete"))?;
    if super::mapping::of_linear(&found.state.kind).is_some_and(IssueState::is_terminal) {
        return Ok(IssueCloseOut::AlreadyDone);
    }
    let tables = reads::tables(shared, account)
        .await
        .map_err(|problem| failed(problem, "read the team of a Linear issue"))?;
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
        tracing::warn!("a Linear issue's team has no completed state");
        return Err(ClosingReason::NoDoneState);
    };
    reads::write(shared, account, &found.id, json!({"stateId": done.id}))
        .await
        .map(|_| IssueCloseOut::Closed)
        .map_err(|problem| failed(problem, "complete a Linear issue"))
}
