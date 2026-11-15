//! The source's side of a Move (ADR 0194). Part C1.
#![expect(
    clippy::unused_async,
    reason = "part C1 fills the stubs in, and they await then"
)]

use std::sync::Arc;

use ensemblr_core::{EnvironmentId, MoveId, WorkspaceId};
use ensemblr_protocol::{BlobChunk, MoveCheck, MoveFailure, MovePrepared, MoveState};

use super::not_built;
use crate::shared::Shared;

/// Whether `workspace` can move now, and what the dialog shows. Holds
/// nothing.
pub(crate) async fn check(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
) -> Result<MoveCheck, MoveFailure> {
    not_built()
}

/// Holds `workspace`, checks it isn't busy and writes the package.
pub(crate) async fn prepare(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _to: EnvironmentId,
) -> Result<MovePrepared, MoveFailure> {
    not_built()
}

/// Up to `len` bytes of the package from `offset`; refreshes the hold.
pub(crate) async fn read(
    _shared: &Shared,
    _mv: MoveId,
    _offset: u64,
    _len: u32,
) -> Result<BlobChunk, MoveFailure> {
    not_built()
}

/// The commit point: archives the source's copy and writes `MovedAway`.
/// Asked again for a finished Move, it answers `Ok`.
pub(crate) async fn finish(_shared: &Arc<Shared>, _mv: MoveId) -> Result<(), MoveFailure> {
    not_built()
}

/// Lifts the hold and deletes the package; the source stays live.
pub(crate) async fn abandon(_shared: &Arc<Shared>, _mv: MoveId) -> Result<(), MoveFailure> {
    not_built()
}

/// What became of `mv`.
pub(crate) fn status(_shared: &Shared, _mv: MoveId) -> MoveState {
    MoveState::Unknown
}
