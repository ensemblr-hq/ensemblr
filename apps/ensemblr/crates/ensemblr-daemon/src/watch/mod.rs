//! The one file watcher of the daemon, with a set of registrations per
//! open Workspace (ADR 0108): directories only, not ignored ones, nothing
//! from `.git/` but `HEAD`, `refs/` and `packed-refs`, debounced per
//! Workspace. One `notify` watcher, not one per Workspace, so the daemon
//! never runs out of inotify instances (phase 4, Builder D).
#![expect(
    dead_code,
    clippy::unnecessary_wraps,
    clippy::unused_self,
    reason = "step 0 stubs; Builder D implements them"
)]

use std::path::PathBuf;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::WatchProblem;

use crate::git::WorkspaceGit;

/// What changed in one Workspace over one debounce window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Batch {
    /// Worktree paths that changed, not ignored.
    pub(crate) paths: Vec<PathBuf>,
    /// `HEAD`, a branch, a remote-tracking ref or `packed-refs` changed.
    pub(crate) refs: bool,
    /// Events were lost; work everything out again.
    pub(crate) rescan: bool,
}

/// The watcher.
#[derive(Debug, Default)]
pub(crate) struct Watch {}

impl Watch {
    /// Starts watching `workspace`'s worktree and git.
    pub(crate) fn open(
        &self,
        workspace: WorkspaceId,
        git: &WorkspaceGit,
    ) -> Result<(), WatchProblem> {
        let _ = (workspace, git);
        Ok(())
    }

    /// Stops watching `workspace`.
    pub(crate) fn close(&self, workspace: WorkspaceId) {
        let _ = workspace;
    }
}
