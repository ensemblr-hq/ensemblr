//! The Sync server as the lease reaches it until A's engine implements
//! [`SyncPort`]: never signed in, so every Workspace's work runs here.
//!
//! Merge step (orchestrator, once A is in): [`port`]'s body becomes
//! `&shared.sync.engine` and this file's `StandIn` goes.

use std::future::ready;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::{MachineId, WorkspaceId};
use ensemblr_event::BlobRef;
use ensemblr_protocol::SyncStatus;

use crate::shared::Shared;
use crate::sync::port::{Claim, SyncPort, SyncProblem};

/// The port the lease uses.
pub(crate) fn port(_shared: &Shared) -> &impl SyncPort {
    &StandIn
}

/// A port that is never signed in.
#[derive(Debug)]
struct StandIn;

/// Every request's answer: not signed in.
fn signed_out<T: Send>() -> impl Future<Output = Result<T, SyncProblem>> + Send {
    ready(Err(SyncProblem::NotSignedIn))
}

impl SyncPort for StandIn {
    fn round(&self, _within: Duration) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        signed_out()
    }

    fn claim(
        &self,
        _workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        signed_out()
    }

    fn renew(
        &self,
        _workspace: WorkspaceId,
        _lease: u64,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        signed_out()
    }

    fn release(
        &self,
        _workspace: WorkspaceId,
        _lease: u64,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        signed_out()
    }

    fn upload(
        &self,
        _files: &[&Path],
    ) -> impl Future<Output = Result<Vec<BlobRef>, SyncProblem>> + Send {
        signed_out()
    }

    fn download(
        &self,
        _blob: &BlobRef,
        _to: &Path,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        signed_out()
    }

    fn max_file(&self) -> u64 {
        0
    }

    fn status(&self) -> SyncStatus {
        SyncStatus::SignedOut
    }

    fn this_machine(&self) -> Option<MachineId> {
        None
    }

    fn others(&self) -> bool {
        false
    }
}
