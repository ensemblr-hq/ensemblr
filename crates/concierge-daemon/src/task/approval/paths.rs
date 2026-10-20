//! Whether what a delete touches stays inside the Task's Scratch, with
//! symlinks followed the way the system follows them.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// Something a delete touches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    /// The path, absolute.
    pub(super) path: PathBuf,
    /// Whether the path itself may go, as with `rm path`, or only what is
    /// below it, as with `find . -delete` or `rsync --delete`.
    pub(super) itself: bool,
    /// Whether a symlink at the path's end is followed rather than deleted
    /// itself: the path ends in a slash or `.`, or the program follows
    /// symlinks, as `shred` does.
    pub(super) follows: bool,
}

impl Target {
    /// Only what is below `path`.
    pub(super) fn below(path: PathBuf) -> Self {
        Self {
            path,
            itself: false,
            follows: false,
        }
    }
}

/// `path` with `.` and `..` read away as `cd` reads them: `a/b/..` is `a`,
/// whatever `b` is.
pub(super) fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Whether `target` stays inside `scratch`, the Scratch's canonical path.
/// The Scratch itself is not inside it; what is below it is.
pub(super) fn inside(target: &Target, scratch: &Path) -> bool {
    let path = settle(&target.path);
    let (resolved, strictly) = if target.itself && !target.follows {
        // The last component is deleted as it is, even when it's a symlink.
        match (path.parent(), path.file_name()) {
            (Some(parent), Some(name)) => (real(parent).join(name), true),
            _ => return false,
        }
    } else {
        (real(&path), target.itself)
    };
    resolved.starts_with(scratch) && !(strictly && resolved == scratch)
}

/// `path` with `.` and `..` read away as the system reads them: `a/b/..`
/// is the directory above wherever `b` leads, when `b` is a symlink.
fn settle(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if let Ok(real) = fs::canonicalize(&out) {
                    out = real;
                }
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `path` with every symlink in the part of it that exists followed.
fn real(path: &Path) -> PathBuf {
    let mut missing = Vec::new();
    let mut existing = path;
    loop {
        if let Ok(real) = fs::canonicalize(existing) {
            return missing
                .iter()
                .rev()
                .fold(real, |real, name| real.join(name));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name);
                existing = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}
