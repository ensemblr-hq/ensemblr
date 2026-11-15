//! The hold (ADR 0194): from Prepare until Finish or Abandon, the source
//! refuses whatever would change the Workspace's files or start work in it
//! with `MoveFailure::Moving`. Checked in `ops::answer`, before routing, and
//! at the choke points a turn or a queue drain goes through. Part C1.

use ensemblr_core::{MoveId, WorkspaceId};
use ensemblr_protocol::{Failure, MoveFailure, Request};

use crate::shared::Shared;

/// Holds `workspace` for `mv`, under the Workspace lock.
///
/// # Errors
///
/// `MoveFailure::Moving` when another Move holds it.
pub(crate) fn hold(
    _shared: &Shared,
    _workspace: WorkspaceId,
    _mv: MoveId,
) -> Result<(), MoveFailure> {
    super::not_built()
}

/// Lifts the hold on `workspace`.
pub(crate) fn release(_shared: &Shared, _workspace: WorkspaceId) {}

/// The Move that holds `workspace`, if one does.
pub(crate) fn holding(_shared: &Shared, _workspace: WorkspaceId) -> Option<MoveId> {
    None
}

/// The refusal for a `request` that would change a held Workspace, for
/// `ops::answer` to give before it routes anything.
pub(crate) fn refuses(_shared: &Shared, _request: &Request) -> Option<Failure> {
    None
}
