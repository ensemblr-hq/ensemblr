//! The Sync server as the hand-over reaches it until Builder A's engine
//! implements [`SyncPort`]: signed out, so nothing moves and no idle part
//! is written. At the merge, `handover::port` returns `&shared.sync.engine`
//! and this file goes.

use std::future::{Future, ready};
use std::path::Path;
use std::time::Duration;

use ensemblr_core::{MachineId, WorkspaceId};
use ensemblr_event::BlobRef;
use ensemblr_protocol::SyncStatus;

use crate::sync::port::{Claim, SyncPort, SyncProblem};

/// A port that is never signed in.
#[derive(Debug)]
pub(super) struct Unbuilt;

impl SyncPort for Unbuilt {
    fn round(&self, _within: Duration) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        ready(Err(SyncProblem::NotSignedIn))
    }

    fn claim(
        &self,
        _workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        ready(Err(SyncProblem::NotSignedIn))
    }

    fn renew(
        &self,
        _workspace: WorkspaceId,
        _lease: u64,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        ready(Err(SyncProblem::NotSignedIn))
    }

    fn release(
        &self,
        _workspace: WorkspaceId,
        _lease: u64,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        ready(Err(SyncProblem::NotSignedIn))
    }

    fn upload(
        &self,
        _files: &[&Path],
    ) -> impl Future<Output = Result<Vec<BlobRef>, SyncProblem>> + Send {
        ready(Err(SyncProblem::NotSignedIn))
    }

    fn download(
        &self,
        _blob: &BlobRef,
        _to: &Path,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        ready(Err(SyncProblem::NotSignedIn))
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
