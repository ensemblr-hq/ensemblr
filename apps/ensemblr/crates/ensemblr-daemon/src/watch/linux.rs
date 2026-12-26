//! Linux: an inotify watch covers one directory, not a tree, so every
//! directory git doesn't ignore gets a watch of its own, and one that
//! appears is walked and watched as it shows up.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use notify::RecursiveMode;

use crate::git::read::{self, Ignores};

/// An inotify watch added or removed leaves the others reporting.
pub(super) const CHANGES_LOSE_EVENTS: bool = false;

/// An inotify watch is on a directory, not on its path: once that directory
/// went, another one made there needs a watch of its own.
pub(super) const WATCHES_FOLLOW_DIRECTORIES: bool = true;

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

/// What to watch for the index of `repo`, whose worktree is `worktree`: each
/// directory above a tracked file that isn't in `held`. A symbolic link in a
/// directory's place isn't followed.
pub(super) fn tracked(
    repo: Option<&gix::Repository>,
    worktree: &Path,
    held: &HashSet<PathBuf>,
) -> Vec<(PathBuf, RecursiveMode)> {
    let Some(index) = repo.and_then(|repo| read::index(repo).ok()) else {
        return Vec::new();
    };
    let mut found = BTreeSet::new();
    let mut last = PathBuf::new();
    for entry in index.entries() {
        let Ok(path) = gix::path::from_bstr(entry.path(&index)) else {
            continue;
        };
        let Some(parent) = path.parent().filter(|parent| *parent != last) else {
            continue;
        };
        parent.clone_into(&mut last);
        let mut directory = worktree.to_path_buf();
        for part in parent.components() {
            directory.push(part);
            if held.contains(&directory) || found.contains(&directory) {
                continue;
            }
            if !fs::symlink_metadata(&directory).is_ok_and(|meta| meta.is_dir()) {
                break;
            }
            found.insert(directory.clone());
        }
    }
    found
        .into_iter()
        .map(|directory| (directory, RecursiveMode::NonRecursive))
        .collect()
}

/// Every directory of `worktree` to watch from `tops` down, by `repo`'s
/// ignore rules.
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

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fs;

    use super::tracked;
    use crate::git::read::{self, tests::git};
    use crate::stats::tests::repo;

    #[test]
    fn the_index_asks_for_the_directories_of_its_files_that_are_not_held() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::create_dir_all(worktree.join("target/deep")).unwrap();
        fs::create_dir_all(worktree.join("src")).unwrap();
        fs::write(worktree.join("target/deep/keep.txt"), "kept\n").unwrap();
        fs::write(worktree.join("src/a.rs"), "a\n").unwrap();
        git(
            worktree,
            &["add", "--force", "target/deep/keep.txt", "src/a.rs"],
        );
        let opened = read::open(worktree).unwrap();
        let held = HashSet::from([worktree.join("src")]);
        let wanted = |held: &HashSet<_>| -> Vec<_> {
            tracked(Some(&opened), worktree, held)
                .into_iter()
                .map(|(path, _)| path)
                .collect()
        };

        assert_eq!(
            wanted(&held),
            [worktree.join("target"), worktree.join("target/deep")]
        );
        fs::rename(worktree.join("target"), worktree.join("moved")).unwrap();
        std::os::unix::fs::symlink("moved", worktree.join("target")).unwrap();
        assert!(wanted(&held).is_empty(), "a link isn't followed");
    }
}
