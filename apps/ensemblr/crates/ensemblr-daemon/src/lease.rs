//! Builder C (phase 16): the Workspace lease (ADR 0113; Concierge ADR
//! 0077), on the server's turn lease through [`crate::sync::port::SyncPort`].
//! This Machine claims a Workspace the first time it changes it here,
//! keeps the lease while idle and renews it, and gives it up only for a
//! Hand-over once idle: last part, events pushed, then the release. A
//! request a non-holder can't run waits (a message, parked in order) or is
//! refused with `workspace_elsewhere` ([`intercept`]); a lost lease keeps
//! this Machine's later changes as an Orphaned ref.

#![expect(
    clippy::unused_async,
    reason = "step 0's stubs; each awaits once its Builder writes it"
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{Busy, Failure, Request, Response, WorkspaceSyncView};
use tokio::sync::watch;

use crate::shared::Shared;

/// What keeps each busy Workspace busy; one that isn't listed is idle.
pub(crate) type BusyWorkspaces = BTreeMap<WorkspaceId, Vec<Busy>>;

/// Each Workspace's lease while the daemon runs.
#[derive(Debug)]
pub(crate) struct Leases {
    busy: watch::Sender<BusyWorkspaces>,
}

impl Default for Leases {
    fn default() -> Self {
        Self {
            busy: watch::Sender::new(BusyWorkspaces::new()),
        }
    }
}

/// The answer to `request` when the lease decides it, before it is
/// routed: a message parked for the lease, or `workspace_elsewhere` for a
/// run script, a terminal, a checkpoint restore, an archive or a restore
/// another Machine holds the Workspace for. `None` lets it through; a
/// change this Machine makes first claims the lease.
pub(crate) async fn intercept(
    _shared: &Arc<Shared>,
    _request: &Request,
) -> Option<Result<Response, Failure>> {
    None
}

/// Follows which Workspaces are busy: a turn, a queued message, a run or
/// setup script, a compute-queue job (terminals don't count).
#[expect(dead_code, reason = "B's idle-part timer follows it")]
pub(crate) fn idle_changes(shared: &Shared) -> watch::Receiver<BusyWorkspaces> {
    shared.sync.leases.busy.subscribe()
}

/// Every Workspace's lease, Orphaned refs and Collaborators, for the
/// feed.
#[expect(dead_code, reason = "A's feed reads it")]
pub(crate) fn views(_shared: &Shared) -> Vec<WorkspaceSyncView> {
    Vec::new()
}

/// `Sync(Workspace)` once this Machine asked for `workspace`'s lease.
pub(crate) async fn move_here(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _stop_work: bool,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// `Sync(Workspace)` once this Machine stopped asking and dropped the
/// parked messages.
pub(crate) async fn keep_it_there(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// Claims again the leases this Machine held when it stopped.
pub(crate) fn started(_shared: &Arc<Shared>) {}
