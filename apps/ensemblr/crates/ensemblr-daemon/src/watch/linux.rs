//! Linux: an inotify watch covers one directory, not a tree, so every
//! directory git doesn't ignore gets a watch of its own, and one that
//! appears is walked and watched as it shows up.

use std::fs;
use std::path::{Path, PathBuf};

use notify::RecursiveMode;

use crate::git::read::{self, Ignores};

/// An inotify watch added or removed leaves the others reporting.
pub(super) const CHANGES_LOSE_EVENTS: bool = false;

/// What to watch for a worktree: each directory in it that git doesn't
/// ignore.
pub(super) fn worktree(worktree: &Path) -> Vec<(PathBuf, RecursiveMode)> {
    match read::open(worktree) {
        Ok(repo) => below(&repo, worktree, &[worktree.to_path_buf()]),
        Err(error) => {
            tracing::warn!(%error, worktree = %worktree.display(), "couldn't read a worktree's ignore rules");
            vec![(worktree.to_path_buf(), RecursiveMode::NonRecursive)]
        }
    }
}

/// What to watch for `directories` that appeared in `worktree`, none of
/// them ignored: each, and each directory below it that git doesn't
/// ignore.
pub(super) fn created(
    repo: Option<&gix::Repository>,
    worktree: &Path,
    directories: &[PathBuf],
) -> Vec<(PathBuf, RecursiveMode)> {
    match repo {
        Some(repo) if !directories.is_empty() => below(repo, worktree, directories),
        _ => Vec::new(),
    }
}

fn below(
    repo: &gix::Repository,
    worktree: &Path,
    tops: &[PathBuf],
) -> Vec<(PathBuf, RecursiveMode)> {
    let mut ignores = Ignores::new(repo).ok();
    let mut found = Vec::new();
    let mut todo = tops.to_vec();
    while let Some(directory) = todo.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_name() == ".git" || !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let path = entry.path();
            let skipped = path.strip_prefix(worktree).is_ok_and(|relative| {
                ignores
                    .as_mut()
                    .is_some_and(|rules| rules.ignores(relative, true))
            });
            if !skipped {
                todo.push(path);
            }
        }
        found.push((directory, RecursiveMode::NonRecursive));
    }
    found
}
