//! A Workspace's events and local rows, taken out of the source's store and
//! put in the target's (ADR 0194, §4). `state.json` in the package. Part C2.

use ensemblr_core::WorkspaceId;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_protocol::MoveFailure;
use rusqlite::Transaction;
use serde::{Deserialize, Serialize};

use super::not_built;
use crate::shared::Shared;

/// Everything of a Workspace that moves besides its files: its Subject's
/// events and the local rows of the tables that travel.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MovedState {
    /// Every event of the Workspace's Subject, in log order, unchanged.
    pub(crate) events: Vec<MovedEvent>,
    /// The local rows.
    pub(crate) rows: LocalRows,
}

/// One event as the package carries it: the log's id, clock and payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MovedEvent {
    /// The Machine that wrote it, as its id's text.
    pub(crate) machine: String,
    /// Its number among that Machine's events.
    pub(crate) sequence: u64,
    /// Its clock, packed (`Hlc::to_packed`).
    pub(crate) at: i64,
    /// The JSON exactly as first written.
    pub(crate) payload: String,
}

/// The rows of the tables that travel, one JSON object per row, one array
/// per table. `workspace_places`, `setup_marks`, `terminals`, `archives`,
/// `session_links`, `pr_snapshots`, `github_threads` and `control_ledger`
/// stay behind.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LocalRows {
    /// `timeline` of the Workspace's Sessions.
    pub(crate) timeline: Vec<serde_json::Value>,
    /// `branch_points`.
    pub(crate) branch_points: Vec<serde_json::Value>,
    /// `session_allowances`.
    pub(crate) session_allowances: Vec<serde_json::Value>,
    /// `session_connectors`.
    pub(crate) session_connectors: Vec<serde_json::Value>,
    /// `queued_messages` with `parked = 1`.
    pub(crate) queued_messages: Vec<serde_json::Value>,
    /// `comment_positions` of the Workspace.
    pub(crate) comment_positions: Vec<serde_json::Value>,
}

/// The source's events and rows for `workspace`. Part C1 calls it.
pub(crate) fn export(_shared: &Shared, _workspace: WorkspaceId) -> Result<MovedState, MoveFailure> {
    not_built()
}

/// Puts `state` in the target's store inside `tx`, then appends `arrived`.
pub(crate) fn import(
    _tx: &Transaction<'_>,
    _state: &MovedState,
    _arrived: WorkspaceEvent,
) -> Result<(), MoveFailure> {
    not_built()
}
