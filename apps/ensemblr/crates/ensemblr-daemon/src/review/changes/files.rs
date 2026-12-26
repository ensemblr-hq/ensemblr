//! All files' reads (plan §2.3, less phase 8's index and search): a file
//! by path, in the worktree or anywhere an agent cited, and a page of a
//! directory with git's ignored entries flagged.

use std::fs;
use std::path::{Component, Path, PathBuf};

use ensemblr_core::RepoPath;
use ensemblr_protocol::{DirEntry, DirEntryKind, DirListing, FileRef, ReviewFailure, TextAnswer};
use gix::Repository;

use super::Fault;
use super::engine::{Caches, answer};
use crate::context_files::shared_context;
use crate::git::read::Ignores;
use crate::stats::side::{self, Reader};

/// The most entries one page lists.
pub(super) const PAGE: u32 = 500;

/// The most entries an ignored directory lists.
const IGNORED_MOST: usize = 200;

/// A directory with more entries than this is never expanded by itself.
const LARGE_DIR: usize = 2000;

/// `file` as it is now. A worktree file reads as git would compare it; a
/// path that resolves outside the worktree, symbolic links followed, reads
/// as it is and is badged outside.
pub(super) fn read(
    repo: &Repository,
    caches: &Caches,
    file: &FileRef,
) -> Result<TextAnswer, Fault> {
    let (root, real) = resolve(repo, file)?;
    let unreadable = unreadable(file);
    let inside = real
        .strip_prefix(&root)
        .ok()
        .and_then(Path::to_str)
        .map(str::to_owned);
    let shared = shared_context(&root).is_some_and(|context| real.starts_with(context));
    let side = match &inside {
        Some(relative) => Reader::new(repo)?.worktree(relative)?.ok_or(unreadable)?,
        None => side::raw_file(&real)?,
    };
    let known = caches.put_text(&side);
    let resolved = matches!(file, FileRef::External { .. }).then_some(real);
    Ok(answer(&known, inside.is_none() && !shared, resolved))
}

/// The refusal for a `file` that can't be read.
fn unreadable(file: &FileRef) -> Fault {
    match file {
        FileRef::Workspace { path } => ReviewFailure::NotAFile { path: path.clone() }.into(),
        FileRef::External { path } => ReviewFailure::FileUnreadable {
            path: path.display().to_string(),
        }
        .into(),
    }
}

/// The worktree's root and the real path of `file`, symbolic links
/// followed: what [`read`] reads, and what a picture's bytes are read from.
pub(super) fn resolve(repo: &Repository, file: &FileRef) -> Result<(PathBuf, PathBuf), Fault> {
    let root = worktree(repo)?;
    let wanted = match file {
        FileRef::Workspace { path } => root.join(path.as_str()),
        FileRef::External { path } => anchored(
            path,
            &root,
            std::env::var_os("HOME").map(PathBuf::from).as_deref(),
        ),
    };
    let real = fs::canonicalize(&wanted)
        .ok()
        .filter(|real| real.is_file())
        .ok_or_else(|| unreadable(file))?;
    Ok((root, real))
}

/// The worktree's root, symbolic links resolved.
fn worktree(repo: &Repository) -> Result<PathBuf, Fault> {
    repo.workdir()
        .and_then(|root| fs::canonicalize(root).ok())
        .ok_or_else(|| {
            Fault::from(ReviewFailure::FileUnreadable {
                path: String::new(),
            })
        })
}

/// Where an agent's `path` points: `~/` is `home`, an absolute path is
/// itself, and a relative one is taken from `root`, any `..` that would
/// climb out of it dropped, so it is anchored on the root again.
pub(super) fn anchored(path: &Path, root: &Path, home: Option<&Path>) -> PathBuf {
    if let (Ok(rest), Some(home)) = (path.strip_prefix("~"), home) {
        return home.join(rest);
    }
    if path.is_absolute() {
        return path.to_owned();
    }
    let mut parts: Vec<&std::ffi::OsStr> = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(part) => parts.push(part),
            Component::ParentDir => {
                parts.pop();
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    parts
        .iter()
        .fold(root.to_owned(), |path, part| path.join(part))
}

/// `entry` of `dir` (`None`: the root) as a listing shows it: its kind and
/// repository path. `.context` is a directory where the checkout `shares` it.
/// `None` for a name that isn't a repository path, or an unreadable entry.
fn child(
    entry: &fs::DirEntry,
    dir: Option<&RepoPath>,
    shares: bool,
) -> Option<(DirEntryKind, RepoPath)> {
    let name = entry.file_name().into_string().ok()?;
    let path = match dir {
        Some(dir) => dir.join(&name).ok()?,
        None => RepoPath::parse(&name).ok()?,
    };
    let kind = entry.file_type().ok()?;
    let kind = if shares && path.as_str() == ".context" {
        DirEntryKind::Directory
    } else if kind.is_symlink() {
        DirEntryKind::Symlink
    } else if kind.is_dir() {
        DirEntryKind::Directory
    } else {
        DirEntryKind::File
    };
    Some((kind, path))
}

/// A page of `dir` (`None`: the root): directories first, then by name,
/// `limit` entries (at most [`PAGE`]) from `offset`. An ignored directory
/// lists at most 200.
pub(super) fn list(
    repo: &Repository,
    dir: Option<&RepoPath>,
    offset: u32,
    limit: u32,
) -> Result<DirListing, Fault> {
    let root = worktree(repo)?;
    let not_a_directory = || {
        dir.map_or_else(
            || {
                Fault::from(ReviewFailure::FileUnreadable {
                    path: String::new(),
                })
            },
            |path| Fault::from(ReviewFailure::NotADirectory { path: path.clone() }),
        )
    };
    let full = dir.map_or_else(|| root.clone(), |dir| root.join(dir.as_str()));
    let context = shared_context(&root);
    let real = fs::canonicalize(&full)
        .ok()
        .filter(|real| {
            real.is_dir()
                && (real.starts_with(&root)
                    || context
                        .as_ref()
                        .is_some_and(|context| real.starts_with(context)))
        })
        .ok_or_else(not_a_directory)?;
    let mut ignores = Ignores::new(repo)?;
    let ignored_dir = dir.is_some_and(|dir| ignores.ignores(Path::new(dir.as_str()), true));
    let mut entries: Vec<(DirEntryKind, RepoPath)> = fs::read_dir(&real)
        .map_err(|_| not_a_directory())?
        .filter_map(Result::ok)
        .filter_map(|entry| child(&entry, dir, context.is_some()))
        .collect();
    entries.sort_by(|(one, a), (two, b)| {
        (*one != DirEntryKind::Directory, a.file_name())
            .cmp(&(*two != DirEntryKind::Directory, b.file_name()))
    });
    let total = entries.len();
    let shown = if ignored_dir {
        total.min(IGNORED_MOST)
    } else {
        total
    };
    let start = usize::try_from(offset).unwrap_or(usize::MAX).min(shown);
    let end = start
        .saturating_add(usize::try_from(limit.min(PAGE)).unwrap_or(usize::MAX))
        .min(shown);
    let page = entries
        .drain(start..end)
        .map(|(kind, path)| {
            let directory = kind == DirEntryKind::Directory;
            DirEntry {
                ignored: ignored_dir || ignores.ignores(Path::new(path.as_str()), directory),
                large: directory && is_large(&root, &path),
                kind,
                path,
            }
        })
        .collect();
    Ok(DirListing {
        dir: dir.cloned(),
        entries: page,
        more: u32::try_from(shown - end).unwrap_or(u32::MAX),
    })
}

/// Whether a directory is never expanded by itself: `node_modules`, or
/// one with more than 2,000 entries.
fn is_large(root: &Path, path: &RepoPath) -> bool {
    path.file_name() == "node_modules"
        || fs::read_dir(root.join(path.as_str()))
            .is_ok_and(|entries| entries.take(LARGE_DIR + 1).count() > LARGE_DIR)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::anchored;

    #[test]
    fn an_agents_path_is_anchored_on_home_itself_or_the_root() {
        let (root, home) = (Path::new("/w/root"), Some(Path::new("/home/me")));

        assert_eq!(
            anchored(Path::new("~/notes.md"), root, home),
            PathBuf::from("/home/me/notes.md")
        );
        assert_eq!(
            anchored(Path::new("/etc/hosts"), root, home),
            PathBuf::from("/etc/hosts")
        );
        assert_eq!(
            anchored(Path::new("src/a.rs"), root, home),
            PathBuf::from("/w/root/src/a.rs")
        );
        assert_eq!(
            anchored(Path::new("../../etc/hosts"), root, home),
            PathBuf::from("/w/root/etc/hosts"),
            "a path that climbs out starts at the root again"
        );
        assert_eq!(
            anchored(Path::new("a/../b"), root, home),
            PathBuf::from("/w/root/b")
        );
    }
}
