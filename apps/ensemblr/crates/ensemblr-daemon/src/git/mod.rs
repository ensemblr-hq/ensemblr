//! Git: reads through gix (`read`), writes through the `git` CLI (`cli`).

pub(crate) mod cli;
pub(crate) mod read;

use std::path::PathBuf;

use ensemblr_core::BaseBranch;

/// Where a live Workspace's git is, as the lifecycle knows it and the
/// watcher and the change stats need it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    dead_code,
    reason = "step 0: the lifecycle makes it, the watcher reads it"
)]
pub(crate) struct WorkspaceGit {
    /// The worktree's root.
    pub(crate) worktree: PathBuf,
    /// Its own git directory, `<common>/worktrees/<name>`, which holds its
    /// `HEAD` and index.
    pub(crate) git_dir: PathBuf,
    /// The Project's git directory, shared by all its worktrees, which
    /// holds `refs/` and `packed-refs`.
    pub(crate) common_dir: PathBuf,
    /// The remote its Base branch tracks, `origin` unless the settings say.
    pub(crate) remote: String,
    /// Its Base branch, if one is known.
    pub(crate) base: Option<BaseBranch>,
}
