//! Each open Workspace's file index, behind the composer's `@` (phase 8,
//! Builder A; phase 10's All files and ⌘P and phase 15's palette search
//! it too).
//!
//! The index is the worktree's files and folders git doesn't ignore,
//! walked with `ignore` off the async runtime the first time a search asks
//! for it, kept current from the watcher's batches while the Workspace is
//! open ([`Indexes::changed`]; a rescan walks again), and dropped when it
//! closes ([`Indexes::forget`]). It holds at most [`CAP`] paths and says
//! so ([`IndexState::Capped`]). A search ranks paths by Concierge's
//! subsequence scorer (`concierge-daemon`'s `files/search.rs`, ported),
//! the file name's matches above the directories', and answers the
//! matched characters' positions; while the walk runs it answers what it
//! has with [`IndexState::Building`].

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{Failure, FileMatch, IndexState};

use crate::shared::Shared;
use crate::watch::Batch;

/// The most paths one Workspace's index holds.
#[expect(dead_code, reason = "phase 8 step 0: Builder A caps the index")]
pub(crate) const CAP: u32 = 200_000;

/// Every open Workspace's index.
#[derive(Debug, Default)]
pub(crate) struct Indexes {}

impl Indexes {
    /// What the watcher saw change in `workspace`'s worktree: keeps its
    /// index current, if it has one. Called on the Workspace's worker,
    /// for every batch; it must not block.
    #[expect(
        clippy::unused_self,
        reason = "phase 8 step 0: Builder A keeps the index"
    )]
    pub(crate) fn changed(&self, workspace: WorkspaceId, batch: &Batch) {
        let _ = (workspace, batch);
    }

    /// `workspace` closed, or went: its index goes.
    #[expect(
        clippy::unused_self,
        reason = "phase 8 step 0: Builder A keeps the index"
    )]
    pub(crate) fn forget(&self, workspace: WorkspaceId) {
        let _ = workspace;
    }
}

/// `workspace`'s files and folders matching `query`, best first, at most
/// `limit`, and how far its index is. An empty query answers the top of
/// the tree.
///
/// # Errors
///
/// `unknown_workspace`; `no_live_workspace` for an archived one.
#[expect(
    clippy::unimplemented,
    reason = "phase 8 step 0: Builder A searches the index"
)]
pub(crate) async fn search(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    query: &str,
    limit: u16,
) -> Result<(Vec<FileMatch>, IndexState), Failure> {
    let _ = (shared, workspace, query, limit);
    unimplemented!("phase 8, Builder A")
}
