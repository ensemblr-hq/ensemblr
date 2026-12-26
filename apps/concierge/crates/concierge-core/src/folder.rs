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

/// Whether Claude may change what is in a Folder (ADR 0093).
///
/// A Project sets it for each of its Folders, and a Task for its own and
/// its Project's; the stricter of the two wins, so a Task can make a
/// Project's Folder read-only for itself but never writable. The order
/// says which is stricter: `ReadOnly` is the greater.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FolderMode {
    /// Claude reads and writes the Folder, as long as the Access level
    /// reaches Folders. Every Folder starts so.
    #[default]
    ReadAndWrite,
    /// Claude reads the Folder and every write fails, through its file
    /// tools and from a shell, at every Access level including Full access.
    ReadOnly,
}

impl FolderMode {
    /// The mode for a flag that says whether the Folder is read only.
    #[must_use]
    pub const fn read_only_if(read_only: bool) -> Self {
        if read_only {
            Self::ReadOnly
        } else {
            Self::ReadAndWrite
        }
    }

    /// Whether Claude can only read the Folder.
    #[must_use]
    pub const fn is_read_only(self) -> bool {
        matches!(self, Self::ReadOnly)
    }

    /// The stricter of this mode and `other`.
    #[must_use]
    pub fn stricter(self, other: Self) -> Self {
        self.max(other)
    }

    /// The words the user reads for it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ReadAndWrite => "Read and write",
            Self::ReadOnly => "Read only",
        }
    }
}

impl fmt::Display for FolderMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// `marks` with `folder` marked read only, or with its mark taken away for
/// [`FolderMode::ReadAndWrite`]. Each Folder is marked once.
pub(crate) fn marked(mut marks: Vec<Folder>, folder: Folder, mode: FolderMode) -> Vec<Folder> {
    marks.retain(|marked| *marked != folder);
    if mode.is_read_only() {
        marks.push(folder);
    }
    marks
}

/// `marks`, a list of read-only Folders' paths, with `folder` marked read
/// only, or no longer marked, as `mode` says. Each path is marked once, at
/// the end; the order of the others stays.
pub fn marked_paths(marks: &[PathBuf], folder: &Path, mode: FolderMode) -> Vec<PathBuf> {
    let others = marks.iter().filter(|marked| *marked != folder).cloned();
    if mode.is_read_only() {
        others.chain([folder.to_path_buf()]).collect()
    } else {
        others.collect()
    }
}

/// The mode `marks` give `folder`.
pub(crate) fn mode_in(marks: &[Folder], folder: &Folder) -> FolderMode {
    FolderMode::read_only_if(marks.contains(folder))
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
    #[test]
    fn marking_a_path_adds_it_once_and_unmarking_takes_it_out() {
        let paths = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<Vec<_>>();
        let marks = paths(&["/a", "/b"]);
        let mark = |folder: &str, mode| super::marked_paths(&marks, folder.as_ref(), mode);

        assert_eq!(
            mark("/c", super::FolderMode::ReadOnly),
            paths(&["/a", "/b", "/c"])
        );
        assert_eq!(
            mark("/a", super::FolderMode::ReadOnly),
            paths(&["/b", "/a"])
        );
        assert_eq!(mark("/a", super::FolderMode::ReadAndWrite), paths(&["/b"]));
        assert_eq!(mark("/c", super::FolderMode::ReadAndWrite), marks);
    }

    use std::path::Path;

    use super::{Folder, FolderMode, Scratch, marked, mode_in};

    #[test]
    fn a_folder_is_read_and_write_unless_marked_read_only() {
        let taxes = Folder::new("/home/ada/Taxes").unwrap();
        let marks = marked(Vec::new(), taxes.clone(), FolderMode::ReadOnly);

        assert_eq!(mode_in(&marks, &taxes), FolderMode::ReadOnly);
        assert_eq!(
            mode_in(&marks, &Folder::new("/home/ada/Bank").unwrap()),
            FolderMode::ReadAndWrite
        );
        assert_eq!(marked(marks, taxes, FolderMode::ReadAndWrite), []);
    }

    #[test]
    fn read_only_is_the_stricter_mode() {
        assert_eq!(FolderMode::default(), FolderMode::ReadAndWrite);
        assert_eq!(
            FolderMode::ReadAndWrite.stricter(FolderMode::ReadOnly),
            FolderMode::ReadOnly
        );
        assert_eq!(
            FolderMode::ReadOnly.stricter(FolderMode::ReadAndWrite),
            FolderMode::ReadOnly
        );
        assert_eq!(FolderMode::ReadOnly.to_string(), "Read only");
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
