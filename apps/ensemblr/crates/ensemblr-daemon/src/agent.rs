//! Phase 11's front door (the lead's): `Request::Agent` and its
//! subscription, routed to the part that owns each, and the state those
//! parts keep in [`Shared`].
//!
//! - Builder B: `sessions::modes` (Plan Mode and AFK, the per-turn
//!   preamble's facts), `sessions::gate` (the gate on every tool call),
//!   `plans` (submission, review, the plan's file), `compute_queue` and
//!   `power` (the sleep inhibitor).
//! - Builder C: `checkpoints` (capture at each turn, list, preview,
//!   restore, prune) and `links` (linked directories).

use std::sync::Arc;

use ensemblr_protocol::{AgentRequest, AgentResponse, Failure, RequestId, Response};

use crate::outbox::{ConnectionId, Subscriber};
use crate::sessions::modes::Modes;
use crate::shared::Shared;
use crate::{checkpoints, compute_queue, continued, links, plans, power, sessions};

/// What phase 11's parts keep while the daemon runs, each its owner's.
#[derive(Debug, Default)]
pub(crate) struct Agent {
    /// The gate's snapshot of each Session's modes (B).
    pub(crate) modes: Modes,
    /// Plans being submitted and handed off (B).
    pub(crate) plans: plans::Plans,
    /// The compute queue (B).
    pub(crate) queue: compute_queue::Queue,
    /// The sleep inhibitor (B).
    pub(crate) power: power::Power,
    /// Each Session's linked directories, and the set its Harness runs
    /// with (C).
    pub(crate) links: links::Links,
    /// What restores left for the next turns to say (C).
    pub(crate) checkpoints: checkpoints::Checkpoints,
    /// What Continue left for the next turns to say (ADR 0243).
    pub(crate) continued: continued::Continued,
}

/// The answer to `request`, but `subscribe_queue`, which the connection's
/// subscription lane sends to [`subscribe`]. Uses `shared` for the daemon state.
///
/// # Errors
///
/// Returns the failure for the requested agent operation.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: AgentRequest,
) -> Result<Response, Failure> {
    match request {
        AgentRequest::SetSessionModes { session, change } => {
            sessions::modes::set(shared, session, change).await
        }
        AgentRequest::AnswerPlan {
            session,
            answer,
            revision,
        } => plans::answer(shared, (session, revision), answer).await,
        AgentRequest::ReadPlan { session } => plans::read(shared, session),
        AgentRequest::ListCheckpoints { workspace, session } => {
            checkpoints::list(shared, workspace, session).await
        }
        AgentRequest::PreviewCheckpoint { workspace, turn } => {
            checkpoints::preview(shared, workspace, turn).await
        }
        AgentRequest::RestoreCheckpoint {
            workspace,
            turn,
            branch,
        } => checkpoints::restore(shared, workspace, turn, branch).await,
        AgentRequest::SetLinkedDirectories { session, dirs } => {
            links::set(shared, session, dirs).await
        }
        AgentRequest::ListLinkedRecents => links::recents(shared),
        AgentRequest::SetSessionConnector {
            session,
            server,
            setting,
        } => crate::connectors::set(shared, session, &server, setting),
        AgentRequest::ListJobs => Ok(compute_queue::list(shared)),
        AgentRequest::CancelJob { job } => compute_queue::cancel(shared, job),
        AgentRequest::JobDetail { job } => {
            let detail = compute_queue::detail(shared, job).await?;
            Ok(Response::Agent(AgentResponse::JobDetail(detail)))
        }
        AgentRequest::StartJobNow { job } => compute_queue::start_now(shared, job),
        AgentRequest::SubscribeQueue => Err(Failure::Unsupported),
    }
}

/// Opens `request`'s subscription.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    request: &AgentRequest,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    match request {
        AgentRequest::SubscribeQueue => Ok(compute_queue::subscribe(shared, subscriber)),
        _ => Err(Failure::Unsupported),
    }
}

/// Ends the subscription `subscription` on `connection`, if it is one of
/// phase 11's. Whether it was.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    compute_queue::unsubscribe(shared, connection, subscription)
}

/// Ends every phase 11 subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    compute_queue::disconnected(shared, connection);
}

/// Runs once the daemon's state is open.
pub(crate) fn started(shared: &Arc<Shared>) {
    compute_queue::follow_updates(shared);
    power::started(shared);
    links::started(shared);
}

/// Runs as the daemon stops: the queue's jobs end with it.
pub(crate) fn stopping(shared: &Shared) {
    compute_queue::stopping(shared);
}
