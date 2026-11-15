//! What refuses a Move (ADR 0194): a turn, a queued message, a run script,
//! the setup script or a compute-queue job. Terminals that are shells don't
//! count. A port of the former lease's busy check. Part C1.
#![expect(
    clippy::unused_async,
    reason = "part C1 fills the stubs in, and they await then"
)]

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::MoveBusy;

use crate::shared::Shared;

/// Everything that is busy in `workspace`; empty when it can move.
pub(crate) async fn of(_shared: &Arc<Shared>, _workspace: WorkspaceId) -> Vec<MoveBusy> {
    Vec::new()
}
