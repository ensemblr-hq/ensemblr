//! Git: reads through gix (`read`), writes through the `git` CLI (`cli`).

pub(crate) mod cli;
pub(crate) mod read;

use std::path::PathBuf;

use ensemblr_core::BaseBranch;
use ensemblr_core::review::pr::PrSnapshot;
use gix::ObjectId;

/// The commits of a branch's pull or merge request, which say what the
/// branch added once its Base branch holds all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RequestCommits {
    /// Its head.
    pub(crate) head: ObjectId,
    /// Where it forked from its base, when the forge says.
    pub(crate) base: Option<ObjectId>,
}

impl From<&PrSnapshot> for RequestCommits {
    /// Takes the commits out of `snapshot`.
    fn from(snapshot: &PrSnapshot) -> Self {
        Self {
            head: ObjectId::Sha1(*snapshot.head.as_bytes()),
            base: snapshot
                .base_commit
                .map(|base| ObjectId::Sha1(*base.as_bytes())),
        }
    }
}

/// Where a live Workspace's git is, as the lifecycle knows it and the
/// watcher and the change stats need it.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// The commits of its branch's pull or merge request, if it has one.
    pub(crate) request: Option<RequestCommits>,
}

impl WorkspaceGit {
    /// Returns whether one watch serves both this and `other`: they differ in
    /// their request at most.
    pub(crate) fn same_watch(&self, other: &Self) -> bool {
        *self
            == Self {
                request: self.request,
                ..other.clone()
            }
    }
}
