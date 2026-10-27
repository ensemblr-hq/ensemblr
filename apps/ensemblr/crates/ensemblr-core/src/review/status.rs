//! One changed file, as the Changes panel lists it: its status (the six of
//! guide 08) and its line counts.

use serde::{Deserialize, Serialize};

use super::ContentHash;
use crate::RepoPath;

/// How a file changed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeStatus {
    /// New and staged.
    Added,
    /// New, not staged, and not ignored.
    Untracked,
    /// Changed.
    Modified,
    /// Gone.
    Deleted,
    /// Moved, perhaps changed too.
    Renamed {
        /// Where it was.
        from: RepoPath,
    },
    /// Unmerged in the index: a merge, rebase or cherry-pick stopped on it.
    Conflicted,
}

/// Lines added and removed in one file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Lines {
    /// Added.
    pub added: u32,
    /// Removed.
    pub removed: u32,
}

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedFile {
    /// Where it is now; where it was for a deleted one.
    pub path: RepoPath,
    /// How it changed.
    pub status: ChangeStatus,
    /// Its line counts; `None` for a binary file and for one over the 8 MiB
    /// the daemon counts (phase 4).
    pub lines: Option<Lines>,
    /// Whether either side is binary.
    pub binary: bool,
    /// The old side's content; `None` when it is new.
    pub old: Option<ContentHash>,
    /// The new side's content; `None` when it is gone.
    pub new: Option<ContentHash>,
}
