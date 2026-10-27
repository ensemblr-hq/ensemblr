//! What the Changes panel and a diff compare (guide 08 §Changes).

use serde::{Deserialize, Serialize};

use super::CommitId;

/// The two sides a change list or a diff compares.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DiffSource {
    /// The merge base of `HEAD` and the Base branch against the worktree,
    /// untracked files included; with no Base branch, as `Uncommitted`
    /// (Ensemblr 0.2 did the same).
    #[default]
    AllChanges,
    /// `HEAD` against the worktree: staged, unstaged and untracked.
    Uncommitted,
    /// One commit against its first parent.
    Commit {
        /// The commit.
        commit: CommitId,
    },
}
