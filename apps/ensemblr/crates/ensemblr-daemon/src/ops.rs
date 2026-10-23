//! The daemon's answers to every request about Projects and Workspaces.
//! `Status`, `Stop` and the subscriptions are the connection's and
//! `live`'s; everything else comes here (phase 4, Builder C).

use std::sync::Arc;

use ensemblr_protocol::{Failure, Request, Response};

use crate::shared::Shared;

/// The answer to `request`.
#[expect(clippy::unused_async, reason = "step 0 stub; Builder C implements it")]
pub(crate) async fn handle(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    let _ = (shared, request);
    Err(Failure::Unsupported)
}

/// Runs once the daemon's state is open: tells the hub every Project and
/// Workspace, and marks a live Workspace whose worktree is gone `Missing`.
pub(crate) fn started(shared: &Arc<Shared>) {
    let _ = (&shared.state, &shared.live.hub);
}

/// Runs as the daemon stops: ends the setup scripts it started.
pub(crate) fn stopping(shared: &Shared) {
    let _ = shared;
}
