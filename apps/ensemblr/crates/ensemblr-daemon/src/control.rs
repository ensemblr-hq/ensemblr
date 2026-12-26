//! Phase 12's front door (the lead's): the control layer in the daemon
//! (ADR 0111). `Request::Control` and its subscription are routed to the
//! part that owns each, the parts' state sits in [`Control`], and the seams
//! the rest of the daemon calls are here.
//!
//! - Builder A: `server` (the loopback server's lifecycle, its tokens, the
//!   status), `launch` (each Harness's and terminal's control environment
//!   and MCP config, the Pi extension, the staged skill), and
//!   `ops::terminal` (terminals, the compute queue's
//!   ops, redaction).
//! - Builder B: `dispatch` (the `Dispatch` the server answers through:
//!   decide, scope, guardrails, confirm, run), `ledger` (the guardrails'
//!   local table), `feed` (confirmations and focus requests on the
//!   control subscription), and `ops::workspace`.
//! - Builder C: `ops::conversation` (delegation, waits, the questionnaire,
//!   plans, naming, the record of a conversation; the interjections every
//!   blocking op ends on).
//! - Phase 13: `bridge` (the Concierge Bridge's control file, its token's
//!   five ops, the mailbox `message_concierge` posts to; ADRs 0124 and 0126).

pub(crate) mod bridge;
pub(crate) mod dispatch;
#[cfg(test)]
pub(crate) use dispatch::run_of;
mod feed;
pub(crate) mod launch;
pub(crate) mod ledger;
pub(crate) mod notifications;
pub(crate) mod ops;
pub(crate) mod server;

pub(crate) use dispatch::spend;
pub(crate) use feed::work_on_issue;

use std::sync::Arc;

use ensemblr_core::terminal::TerminalId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{ControlRequest, Failure, FocusTarget, RequestId, Response};

use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// What phase 12's parts keep while the daemon runs, each its owner's.
#[derive(Debug, Default)]
pub(crate) struct Control {
    /// The server, its port and its tokens (A).
    pub(crate) server: server::Server,
    /// The ledger's lock, the confirmations waiting, the frontier models
    /// approved, the control subscribers (B).
    pub(crate) policy: dispatch::Policy,
    /// The waits, the interjections, the questionnaires (C).
    pub(crate) conversations: ops::conversation::Conversations,
    /// The Concierge Bridge's control file and mailbox (phase 13).
    pub(crate) bridge: bridge::Bridge,
    /// Serializes persistence, replay registration and notification broadcasts.
    pub(crate) notifications: std::sync::Mutex<()>,
}

/// Brings `workspace`'s Dock terminal `terminal` to the front in every app
/// showing that Workspace, as `focus_dock_tab` does: the composer's `!`
/// started it (ADR 0188).
pub(crate) fn show_terminal(shared: &Arc<Shared>, workspace: WorkspaceId, terminal: TerminalId) {
    let _followed = feed::focus(shared, workspace, FocusTarget::DockTab { terminal });
}

/// Whether a confirmation waits for one of `session`'s calls: it needs the
/// user as a permission request does.
pub(crate) fn confirming(shared: &Shared, session: SessionId) -> bool {
    feed::waits_for(shared, session)
}

/// The answer to `request`, but `subscribe`, which the connection's
/// subscription lane sends to [`subscribe`].
///
/// # Errors
///
/// The parts' failures; `unsupported` for `subscribe` here.
pub(crate) fn handle(shared: &Arc<Shared>, request: &ControlRequest) -> Result<Response, Failure> {
    match *request {
        ControlRequest::ClearConciergeNotification { ref id } => notifications::clear(shared, id),
        ControlRequest::Status => Ok(server::status(shared)),
        ControlRequest::AnswerConfirmation {
            confirmation,
            approve,
        } => feed::answer(shared, confirmation, approve),
        ControlRequest::Subscribe => Err(Failure::Unsupported),
    }
}

/// Opens `request`'s subscription to `shared` for `subscriber` and returns the
/// initial snapshot. Set `local` for a subscriber on this Machine.
///
/// # Errors
///
/// `unsupported` for a request that isn't one.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    request: &ControlRequest,
    subscriber: Subscriber,
    local: bool,
) -> Result<Response, Failure> {
    match request {
        ControlRequest::Subscribe => feed::subscribe(shared, subscriber, local),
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

/// Runs as the daemon stops: the Concierge Bridge's control file goes
/// first, then the server.
pub(crate) fn stopping(shared: &Shared) {
    bridge::stopping(shared);
    server::stopping(shared);
}

/// `session`'s Harness process ended: its token goes (A), and what waits
/// on it learns so (C).
pub(crate) fn process_ended(shared: &Shared, session: SessionId) {
    launch::released(shared, session);
}
