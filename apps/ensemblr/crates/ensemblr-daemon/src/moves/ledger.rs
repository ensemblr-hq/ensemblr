//! The Moves each side has seen, kept across restarts so `Status` still
//! answers (ADR 0194, §4.3): `moves_out` on the source, `moves_in` on the
//! target. Part C2 writes the tables; part C1 calls the `out_*` functions.

use ensemblr_core::{EnvironmentId, MoveId, WorkspaceId};
use ensemblr_protocol::{MoveFailure, MoveState};
use rusqlite::Transaction;

use super::not_built;
use crate::shared::Shared;

/// Notes that `mv` of `workspace` to `to` began.
pub(crate) fn out_started(
    _shared: &Shared,
    _mv: MoveId,
    _workspace: WorkspaceId,
    _to: EnvironmentId,
) -> Result<(), MoveFailure> {
    not_built()
}

/// What the source's ledger says became of `mv`.
pub(crate) fn out_state(_shared: &Shared, _mv: MoveId) -> MoveState {
    MoveState::Unknown
}

/// Sets `mv`'s state inside `tx`, so it commits with the event that goes
/// with it.
pub(crate) fn out_set(
    _tx: &Transaction<'_>,
    _mv: MoveId,
    _state: MoveState,
) -> Result<(), MoveFailure> {
    not_built()
}
