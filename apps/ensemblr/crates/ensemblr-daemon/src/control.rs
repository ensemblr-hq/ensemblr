//! Phase 12's front door (the lead's): the control layer in the daemon
//! (ADR 0111). `Request::Control` and its subscription are routed to the
//! part that owns each, the parts' state sits in [`Control`], and the seams
//! the rest of the daemon calls are here.
//!
//! - Builder A: `server` (the loopback server's lifecycle, its tokens, the
//!   status), `launch` (each Harness's and terminal's control environment
//!   and MCP config, the Pi extension, the staged skill), and
//!   `ops::terminal` (terminals, Terminal agents, the compute queue's
//!   ops, redaction).
//! - Builder B: `dispatch` (the `Dispatch` the server answers through:
//!   decide, scope, guardrails, confirm, run), `ledger` (the guardrails'
//!   local table), `feed` (confirmations and focus requests on the
//!   control subscription), and `ops::workspace`.
//! - Builder C: `ops::conversation` (delegation, waits, the questionnaire,
//!   plans, naming, the record of a conversation; the interjections every
//!   blocking op ends on).

#[expect(
    dead_code,
    reason = "step 0: A's server answers through the dispatcher"
)]
mod dispatch;
mod feed;
pub(crate) mod launch;
#[expect(
    dead_code,
    reason = "step 0: B's migration; the orchestrator adds `LOCAL` to the store's list"
)]
mod ledger;
#[expect(
    dead_code,
    reason = "step 0: the dispatcher reaches the handlers once A's server runs it"
)]
pub(crate) mod ops;
mod server;

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_protocol::{ControlRequest, Failure, RequestId, Response};

use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// What phase 12's parts keep while the daemon runs, each its owner's.
#[derive(Debug, Default)]
pub(crate) struct Control {
    /// The server, its port and its tokens (A).
    pub(crate) server: server::Server,
    /// The ledger's lock, the confirmations waiting, the frontier models
    /// approved, the control subscribers (B).
    #[expect(dead_code, reason = "step 0: B reads it")]
    pub(crate) policy: dispatch::Policy,
    /// The waits, the interjections, the questionnaires (C).
    #[expect(dead_code, reason = "step 0: C reads it")]
    pub(crate) conversations: ops::conversation::Conversations,
}

/// The answer to `request`, but `subscribe`, which the connection's
/// subscription lane sends to [`subscribe`].
///
/// # Errors
///
/// The parts' failures; `unsupported` for `subscribe` here.
pub(crate) fn handle(shared: &Arc<Shared>, request: &ControlRequest) -> Result<Response, Failure> {
    match *request {
        ControlRequest::Status => Ok(server::status(shared)),
        ControlRequest::AnswerConfirmation {
            confirmation,
            approve,
        } => feed::answer(shared, confirmation, approve),
        ControlRequest::Subscribe => Err(Failure::Unsupported),
    }
}

/// Opens `request`'s subscription.
///
/// # Errors
///
/// `unsupported` for a request that isn't one.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    request: &ControlRequest,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    match request {
        ControlRequest::Subscribe => Ok(feed::subscribe(shared, subscriber)),
        _ => Err(Failure::Unsupported),
    }
}

/// Ends the subscription `subscription` on `connection`, if it is the
/// control one. Whether it was.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    feed::unsubscribe(shared, connection, subscription)
}

/// `connection` has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    feed::disconnected(shared, connection);
}

/// Runs once the daemon's state is open, before Sessions resume: starts the
/// server.
pub(crate) fn started(shared: &Arc<Shared>) {
    server::started(shared);
}

/// Runs as the daemon stops.
pub(crate) fn stopping(shared: &Shared) {
    server::stopping(shared);
}

/// `session`'s Harness process ended: its token goes (A), and what waits
/// on it learns so (C).
pub(crate) fn process_ended(shared: &Shared, session: SessionId) {
    launch::released(shared, session);
}
