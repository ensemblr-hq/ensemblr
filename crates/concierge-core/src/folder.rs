//! The directories a Task can work in: the Folders the user granted it, and
//! the Scratch it gets either way.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

/// A directory on disk that the user has given a Task access to.
///
/// The path is always absolute. Nothing here checks that the directory
/// exists or resolves `..` and symlinks, because that's I/O. Two Folders are
/// the same when their paths match as written, so the daemon canonicalizes a
/// path before it makes a Folder from it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Folder {
    path: PathBuf,
}

impl Folder {
    /// The Folder at `path`.
    ///
    /// # Errors
    ///
    /// [`RelativePath`] when `path` isn't absolute.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, RelativePath> {
        absolute(path.into()).map(|path| Self { path })
    }

    /// Where the Folder is on disk.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The private directory every Task gets for the files it makes.
///
/// It isn't a Folder, because the user never granted it. Keeping it a
/// separate type means a Scratch can't be passed where a Folder is expected.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    /// The Scratch at `path`.
    ///
    /// # Errors
    ///
    /// [`RelativePath`] when `path` isn't absolute.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, RelativePath> {
        absolute(path.into()).map(|path| Self { path })
    }

    /// Where the Scratch is on disk.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A path that had to be absolute and wasn't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativePath {
    path: PathBuf,
}

impl RelativePath {
    /// The path that was refused.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl fmt::Display for RelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not an absolute path", self.path.display())
    }
}

impl Error for RelativePath {}

/// `path` if it's absolute. A pure check on the text; nothing touches disk.
pub(crate) fn absolute(path: PathBuf) -> Result<PathBuf, RelativePath> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(RelativePath { path })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Folder, Scratch};

    #[test]
    fn a_folder_keeps_its_absolute_path() {
        let folder = Folder::new("/home/ada/Documents/Taxes").unwrap();

        assert_eq!(folder.path(), Path::new("/home/ada/Documents/Taxes"));
    }

    #[test]
    fn a_folder_needs_an_absolute_path() {
        let error = Folder::new("Documents/Taxes").unwrap_err();

        assert_eq!(error.path(), Path::new("Documents/Taxes"));
    }

    #[test]
    fn a_scratch_needs_an_absolute_path() {
        assert!(Scratch::new("/var/lib/concierge/scratch/1").is_ok());
        assert!(Scratch::new("scratch/1").is_err());
    }
}
