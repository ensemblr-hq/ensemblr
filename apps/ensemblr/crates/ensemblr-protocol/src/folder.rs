//! Browsing the Environment's disk (ADR 0193): what the app's folder browser
//! asks when the Project, the clone's destination or a Harness's program
//! lives on another Machine. [`crate::Request::ListFolder`] is answered with
//! [`crate::Response::Folder`]. It lists anything the daemon's user can read,
//! the same reach as a terminal on that Environment (ADR 0190). (`DirListing`
//! is the review's.)

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A folder's contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderListing {
    /// The folder, absolute and canonical.
    pub path: PathBuf,
    /// Its parent; `None` at the root.
    pub parent: Option<PathBuf>,
    /// What it holds, folders first, then by name.
    pub entries: Vec<FolderEntry>,
}

/// One entry of a [`FolderListing`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderEntry {
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: FolderEntryKind,
    /// Its name starts with a dot.
    pub hidden: bool,
}

/// What a [`FolderEntry`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderEntryKind {
    /// A folder.
    Folder,
    /// A file.
    File,
    /// A symbolic link, which the browser doesn't follow.
    Link,
}

/// Why a [`crate::Request::ListFolder`] was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum FolderFailure {
    /// There is nothing at that path.
    #[error("there is no such folder")]
    NotFound,
    /// It is a file, not a folder.
    #[error("it is not a folder")]
    NotAFolder,
    /// The daemon's user may not read it.
    #[error("the folder may not be read")]
    Denied,
}
