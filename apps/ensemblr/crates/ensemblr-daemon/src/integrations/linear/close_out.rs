//! The merge's close-out of a linked Linear issue (plan §2.5 Close-out):
//! this Machine's account for the issue's organization moves it to its
//! team's completed state, Done if there is one; one completed or
//! canceled already is left alone. It runs outside the agent policy: the
//! merge is the human's decision (0.2-ADR 0082). No account here for the
//! organization: nothing moves, and a notice says so.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{IssueState, WorkflowState};
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue};
use ensemblr_protocol::IntegrationsNotice;
use serde_json::json;

use super::{accounts, reads};
use crate::integrations::feed;
use crate::review::merge::{Closing, LinkedIssueCloser};
use crate::shared::Shared;

/// Linear's port for the close-out.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Closer;

impl LinkedIssueCloser for Closer {
    fn complete<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        Box::pin(complete(shared, issue))
    }
}

/// Completes the linked issue through its organization's account and reports the outcome.
async fn complete(shared: &Arc<Shared>, issue: &LinkedIssue) -> IssueCloseOut {
    let Tracker::Linear(reference) = &issue.tracker else {
        return IssueCloseOut::Failed;
    };
    let Some(account) = accounts::by_organization(shared, &reference.organization)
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
        return IssueCloseOut::Failed;
    };
    let found = match reads::lookup(shared, account, reference.issue.as_str()).await {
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
