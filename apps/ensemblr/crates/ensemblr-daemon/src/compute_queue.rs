//! The compute queue (phase 11, Builder B; GLOSSARY; Ensemblr 0.2 ADR
//! 0082; phase 12's §4): app-wide slots for heavy commands, granted
//! round-robin across Workspaces; the user's own heavy scripts and Start
//! now take one at once. Jobs live in memory; ending a Session cancels its
//! jobs; logs go to `<worktree>/.context/compute-queue/<job>.log`. Its
//! settings are `config.json`'s `app.computeQueue`, read live.
//!
//! The gate's heavy verdict stays off until the control layer serves
//! `run_queued` ([`Queue::ops_served`], Q17): until then an agent has no
//! way to queue, and refusing its tests would leave it none to run them.
//! Phase 12's `run_queued`, `wait_for_job` and `cancel_job` call this
//! module's functions (B adds `submit` and `wait` for them).

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::queue::JobId;
use ensemblr_protocol::{AgentFailure, AgentResponse, Failure, RequestId, Response};

use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// The queue: its jobs, slots and subscribers.
#[derive(Debug, Default)]
pub(crate) struct Queue {}

impl Queue {
    /// Whether the control layer serves `run_queued`, so the gate refuses
    /// a heavy command outside the queue. `false` until phase 12.
    #[expect(dead_code, reason = "phase 11 step 0: Builder B's gate reads it")]
    #[expect(
        clippy::unused_self,
        reason = "phase 11 step 0: phase 12 sets what it reads"
    )]
    pub(crate) const fn ops_served(&self) -> bool {
        false
    }
}

/// `ListJobs` → `Agent(Jobs)`.
pub(crate) fn list(shared: &Shared) -> Response {
    let _ = shared;
    // shortcut: step 0's queue holds no job; Builder B keeps them.
    Response::Agent(AgentResponse::Jobs { jobs: Vec::new() })
}

/// `SubscribeQueue` → `Agent(Jobs)`, then `queue_changed` updates.
#[expect(
    clippy::needless_pass_by_value,
    reason = "phase 11 step 0: Builder B keeps the subscriber"
)]
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let _ = subscriber;
    list(shared)
}

/// Ends the queue subscription `subscription` on `connection`. Whether
/// there was one.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let _ = (shared, connection, subscription);
    false
}

/// Ends every queue subscription of `connection`.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    let _ = (shared, connection);
}

/// `CancelJob` → `Done`.
///
/// # Errors
///
/// `agent` `unknown_job`.
pub(crate) fn cancel(shared: &Shared, job: JobId) -> Result<Response, Failure> {
    let _ = shared;
    Err(Failure::Agent(AgentFailure::UnknownJob { job }))
}

/// `StartJobNow` → `Done`.
///
/// # Errors
///
/// `agent` `unknown_job`.
pub(crate) fn start_now(shared: &Shared, job: JobId) -> Result<Response, Failure> {
    let _ = shared;
    Err(Failure::Agent(AgentFailure::UnknownJob { job }))
}

/// `session` closed: its jobs are cancelled.
pub(crate) fn session_ended(shared: &Shared, session: SessionId) {
    let _ = (shared, session);
}

/// The daemon stops: every job's process group is signalled.
pub(crate) fn stopping(shared: &Shared) {
    let _ = shared;
}
