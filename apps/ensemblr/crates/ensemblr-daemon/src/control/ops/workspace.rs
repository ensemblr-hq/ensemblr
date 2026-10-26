//! The Workspace ops (Builder B): tabs and focus (broadcast on the control
//! subscription), the board, pull requests, the diff and its comments,
//! Linear behind its port and a double until phase 14, the Concierge's
//! own ops (phase 13 serves the origin), the gate's and the issue's
//! `/invoke` ops.

use std::sync::Arc;

use ensemblr_control::args::workspace::Args;
use ensemblr_control::{Origin, Reply};

use crate::shared::Shared;

/// Runs a Workspace op. Step 0: none is built.
pub(crate) async fn run(shared: &Arc<Shared>, origin: &Origin, args: Args) -> Reply {
    let _ = shared;
    std::future::ready(()).await;
    super::unavailable(origin, ensemblr_control::OpArgs::Workspace(args).op())
}
