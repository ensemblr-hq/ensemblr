//! The terminal ops (Builder A): Terminal agents, the setup and run
//! scripts and shells through phase 9's terminal service, the compute
//! queue's ops on phase 11's queue (and the heavy gate on `write_terminal`),
//! and `redactText`. The guardrails' counts of what a tree holds are here.

use std::sync::Arc;

use ensemblr_control::args::terminal::Args;
use ensemblr_control::{Origin, Reply, Tree};

use crate::shared::Shared;

/// Runs a terminal op. Step 0: none is built.
pub(crate) async fn run(shared: &Arc<Shared>, origin: &Origin, args: Args) -> Reply {
    let _ = shared;
    std::future::ready(()).await;
    super::unavailable(origin, ensemblr_control::OpArgs::Terminal(args).op())
}

/// How many terminals `tree` holds open (a dock terminal while listed, a
/// script terminal while it runs), for B's terminal guardrail.
pub(crate) fn open_terminals(shared: &Shared, tree: &Tree) -> usize {
    let _ = (shared, tree);
    0
}

/// How many of `tree`'s compute-queue jobs haven't finished, for B's
/// queue guardrail.
pub(crate) fn unfinished_jobs(shared: &Shared, tree: &Tree) -> usize {
    let _ = (shared, tree);
    0
}
