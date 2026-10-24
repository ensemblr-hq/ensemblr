//! The Board's column and order (ADR 0105: the daemon's). A move records
//! `ColumnChanged` with the card's new rank, a key between its new
//! neighbours' (`ensemblr_core::board`), so nothing else is renumbered
//! (phase 7).

use std::sync::Arc;

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::{BoardColumn, WorkspaceId};
use ensemblr_protocol::{Failure, Response};

use super::names::change;
use crate::shared::Shared;

/// `SetColumn`: moves `workspace` to `column`, before the card `before`
/// there, or to its end.
///
/// Phase 7 step 0 keeps phase 4's move, which ignores `before` and gives
/// no rank; Builder B ranks it with `ensemblr_core::board::rank_between`
/// and records a move within one column too.
pub(crate) fn set_column(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    column: BoardColumn,
    before: Option<WorkspaceId>,
) -> Result<Response, Failure> {
    let _ = before;
    change(shared, workspace, |current| {
        (current.column != column).then_some(WorkspaceEvent::ColumnChanged {
            column,
            rank: String::new(),
        })
    })
}
