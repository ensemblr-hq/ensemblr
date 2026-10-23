//! Whether a Folder is read only, as the log keeps it (ADR 0093), and the
//! lists of Folders a stored record keeps.

use std::path::{Path, PathBuf};

use concierge_core::FolderMode;
use serde::{Deserialize, Serialize};

/// Whether a Folder is read only, as the log keeps it (ADR 0093).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredFolderMode {
    #[default]
    ReadAndWrite,
    ReadOnly,
    /// A mode a newer Concierge wrote. It reads as read only, the mode
    /// that allows least, so a Folder is never writable that the user
    /// meant to protect.
    #[serde(other)]
    Unknown,
}

impl StoredFolderMode {
    pub const fn from_mode(mode: FolderMode) -> Self {
        match mode {
            FolderMode::ReadAndWrite => Self::ReadAndWrite,
            FolderMode::ReadOnly => Self::ReadOnly,
        }
    }

    pub const fn to_mode(self) -> FolderMode {
        match self {
            Self::ReadAndWrite => FolderMode::ReadAndWrite,
            Self::ReadOnly | Self::Unknown => FolderMode::ReadOnly,
        }
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes a reference"
    )]
    pub(super) const fn is_read_and_write(&self) -> bool {
        matches!(self, Self::ReadAndWrite)
    }
}

/// `marks` with `folder` marked read only for `mode`, or unmarked for read
/// and write, each Folder once: how a stored record follows a Folder's
/// mode.
pub fn mark(marks: &[PathBuf], folder: &Path, mode: StoredFolderMode) -> Vec<PathBuf> {
    let unmarked = detach(marks, folder);
    if mode.to_mode().is_read_only() {
        attach(&unmarked, folder.to_owned())
    } else {
        unmarked
    }
}

/// `paths` with `path` added at the end, unless it is already there.
pub fn attach(paths: &[PathBuf], path: PathBuf) -> Vec<PathBuf> {
    if paths.contains(&path) {
        paths.to_vec()
    } else {
        paths.iter().cloned().chain([path]).collect()
    }
}

/// `paths` without `path`.
pub fn detach(paths: &[PathBuf], path: &Path) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|kept| kept.as_path() != path)
        .cloned()
        .collect()
}
