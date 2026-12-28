//! The directories a Task reaches whole, and what each is to it.

use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;

use super::Reach;
use crate::places::Places;

/// A directory a Task reaches whole, and what it is to the Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    /// What it is.
    pub kind: RootKind,
    /// Where it is, as the daemon knows it.
    pub path: PathBuf,
}

impl Root {
    /// The root that `path` is to a Task as `kind`.
    pub(super) fn new(kind: RootKind, path: &Path) -> Self {
        Self {
            kind,
            path: path.to_owned(),
        }
    }
}

/// What a [`Root`] is to the Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootKind {
    /// Its Scratch.
    Scratch,
    /// Its Project's directory.
    Project,
    /// One of its Folders, its Project's or its own.
    Folder,
    /// The home directory.
    Home,
}

/// The directories a Task in `places` writes whole at `level`: the Scratch,
/// the Project directory and, from Folder access, the Folders. Home access
/// writes the home directory too, which the builder shows on its own.
pub(super) fn workspace_roots(
    level: AccessLevel,
    places: &Places,
) -> impl Iterator<Item = PathBuf> {
    Reach::roots(level, places)
        .into_iter()
        .filter(|root| root.kind != RootKind::Home)
        .map(|root| root.path)
}
