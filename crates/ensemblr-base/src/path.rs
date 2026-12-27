//! What a path's text alone says.

use std::path::{Component, Path, PathBuf};

/// `path` without `.` and with each `..` taking its parent away, by its
/// text alone (no symlink is read); a trailing `/` goes too. This is how
/// `cd` reads a path: `a/b/..` is `a`, whatever `b` is.
#[must_use]
pub fn lexical(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}
