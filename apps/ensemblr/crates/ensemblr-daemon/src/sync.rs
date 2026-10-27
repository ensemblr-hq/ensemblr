//! Phase 16's front door (the lead's): `Request::Sync` and its
//! subscription, routed to the part that owns each, and the state those
//! parts keep in [`Shared`]. Workspaces sync between Machines through the
//! Sync server both apps share (ADR 0113, and the phase's ADR).
//!
//! - Builder A: this module's `account` (sign-in, the Account file,
//!   sign-out), `engine` (the push socket, rounds, the [`port::SyncPort`]
//!   the others use), `envelope` (sealing and opening events), `feed` (the
//!   subscription) and the store's `ingest`.
//! - Builder B: `handover` (Bundle parts, `.context/`, transcripts and
//!   timelines, Orphaned refs, Projects on this Machine).
//! - Builder C: `lease` (the Workspace lease, Hand-overs, the guards on
//!   requests a non-holder can't run, idleness) and `collaborators`.
//!
//! [`local::LOCAL`] holds the local tables every part writes; the
//! orchestrator registers it as the wave's next `LOCAL_V*`.

mod account;
mod engine;
mod envelope;
pub(crate) mod feed;
pub(crate) mod local;
pub(crate) mod port;

use std::sync::Arc;

use ensemblr_protocol::{Failure, RequestId, Response, SyncRequest};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::{collaborators, handover, lease};

/// What phase 16's parts keep while the daemon runs, each its owner's.
#[derive(Debug)]
pub(crate) struct SyncState {
    /// The Account, the server's session and the rounds (A).
    pub(crate) engine: engine::Engine,
    /// The subscription's subscribers (A).
    pub(crate) feed: feed::Feed,
    /// Each Workspace's lease (C).
    pub(crate) leases: lease::Leases,
    /// Bundle parts being written or applied (B).
    #[expect(dead_code, reason = "B reads it")]
    pub(crate) handover: handover::Handover,
}

impl SyncState {
    /// Each part's state as the daemon starts.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            engine: engine::Engine::new(config),
            feed: feed::Feed::default(),
            leases: lease::Leases::default(),
            handover: handover::Handover::default(),
        }
    }
}

/// What `project` is, from its events or, for a Collaborator, from a
/// Workspace of it its owner shared, when it has no place here.
pub(crate) fn remote_project(
    shared: &Shared,
    project: ensemblr_core::ProjectId,
) -> Option<ensemblr_core::Project> {
    engine::remote::project(shared, project)
}

/// The answer to `request`, but `subscribe`, which the connection's
/// subscription lane sends to [`subscribe`].
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: SyncRequest,
) -> Result<Response, Failure> {
    match request {
        SyncRequest::Overview => engine::overview(shared, false).await,
        SyncRequest::SyncNow => engine::overview(shared, true).await,
        SyncRequest::Subscribe => Err(Failure::Unsupported),
        SyncRequest::RequestSignInCode { server, email } => {
            account::request_code(shared, server, email).await
        }
        SyncRequest::SignIn {
            server,
            email,
            code,
            recovery_key,
        } => account::sign_in(shared, server, email, code, recovery_key).await,
        SyncRequest::SignOut { this_machine_only } => {
            account::sign_out(shared, this_machine_only).await
        }
        SyncRequest::MoveHere {
            workspace,
            stop_work,
        } => lease::move_here(shared, workspace, stop_work).await,
        SyncRequest::KeepItThere { workspace } => lease::keep_it_there(shared, workspace).await,
        SyncRequest::MapProject { project, path } => {
            handover::map_project(shared, project, path).await
        }
        SyncRequest::CloneProjectHere { project } => handover::clone_project(shared, project).await,
        SyncRequest::InviteCollaborator { workspace, email } => {
            collaborators::invite(shared, workspace, email).await
        }
        SyncRequest::RemoveCollaborator { workspace, account } => {
            collaborators::remove(shared, workspace, account).await
        }
    }
}

/// Opens `request`'s subscription.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    request: &SyncRequest,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    match request {
        SyncRequest::Subscribe => Ok(feed::subscribe(shared, subscriber)),
        _ => Err(Failure::Unsupported),
    }
}

/// Ends the subscription `subscription` on `connection`, if it is one of
/// phase 16's. Whether it was.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    feed::unsubscribe(shared, connection, subscription)
}

/// Ends every phase 16 subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    feed::disconnected(shared, connection);
}

/// Runs once the daemon's state is open: signs back in, re-claims the
/// leases this Machine held, starts the idle-part timer.
pub(crate) fn started(shared: &Arc<Shared>) {
    let parts: [fn(&Arc<Shared>); 3] = [engine::started, lease::started, handover::started];
    for started in parts {
        started(shared);
    }
}

/// Runs as the daemon stops. A lease this Machine holds stays held: the
/// server lets it go if the daemon doesn't come back (ADR 0077).
pub(crate) fn stopping(shared: &Shared) {
    engine::stopping(shared);
}
