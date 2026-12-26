//! macOS: one `FSEvents` stream covers a whole tree, and every path added
//! restarts it, so a worktree gets one recursive watch and the watcher's
//! thread drops what git ignores.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use notify::RecursiveMode;

/// `notify` stops the `FSEvents` stream to change its paths and starts one
/// from the present, so what was written in between is never reported.
pub(super) const CHANGES_LOSE_EVENTS: bool = true;

/// `FSEvents` watches a path, whatever comes to be there.
pub(super) const WATCHES_FOLLOW_DIRECTORIES: bool = false;

/// What to watch for a worktree: its root, recursively.
pub(super) fn worktree(worktree: &Path) -> Vec<(PathBuf, RecursiveMode)> {
    vec![(worktree.to_path_buf(), RecursiveMode::Recursive)]
}

/// What to watch for directories that appeared: nothing more, the
/// worktree's watch covers them.
pub(super) fn created(
    _repo: Option<&gix::Repository>,
    _worktree: &Path,
    _directories: &[PathBuf],
) -> Vec<(PathBuf, RecursiveMode)> {
    Vec::new()
}

/// What to watch for the index: nothing more, the worktree's watch covers it.
pub(super) fn tracked(
    _repo: Option<&gix::Repository>,
    _worktree: &Path,
    _held: &HashSet<PathBuf>,
) -> Vec<(PathBuf, RecursiveMode)> {
    Vec::new()
}
