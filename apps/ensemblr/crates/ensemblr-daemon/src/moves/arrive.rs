//! The target's side of a Move (ADR 0194). Part C2.
#![expect(
    clippy::unused_async,
    reason = "part C2 fills the stubs in, and they await then"
)]

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::{MoveId, ProjectId};
use ensemblr_protocol::{MoveFailure, MoveManifest, PendingArrival, WorkspaceSummary};

use super::not_built;
use crate::shared::Shared;

/// Makes room for a package; answers the chunk size.
pub(crate) async fn receive(
    _shared: &Arc<Shared>,
    _manifest: MoveManifest,
    _project: ProjectId,
) -> Result<u32, MoveFailure> {
    not_built()
}

/// Keeps the next bytes, in order; answers the size received.
pub(crate) async fn write(
    _shared: &Shared,
    _mv: MoveId,
    _offset: u64,
    _bytes: &str,
) -> Result<u64, MoveFailure> {
    not_built()
}

/// Checks the hash and restores git, the worktree, `.context/` and the
/// transcripts; the Workspace isn't live yet. Answers the new worktree.
pub(crate) async fn apply(_shared: &Arc<Shared>, _mv: MoveId) -> Result<PathBuf, MoveFailure> {
    not_built()
}

/// Takes the events and rows in and makes the Workspace live. Idempotent.
pub(crate) async fn commit(
    _shared: &Arc<Shared>,
    _mv: MoveId,
) -> Result<WorkspaceSummary, MoveFailure> {
    not_built()
}

/// Removes what `receive` and `apply` made; refused once committed.
pub(crate) async fn discard(_shared: &Arc<Shared>, _mv: MoveId) -> Result<(), MoveFailure> {
    not_built()
}

/// The arrivals not committed or discarded.
pub(crate) fn pending(_shared: &Shared) -> Vec<PendingArrival> {
    Vec::new()
}

/// At start: rolls back half-applied arrivals and sweeps old receiving
/// ones.
pub(crate) fn recover(_shared: &Arc<Shared>) {}
