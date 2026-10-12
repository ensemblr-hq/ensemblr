//! Projects and the files Tasks made, as clients see them.

use std::path::PathBuf;

use concierge_core::{OutputChange, ProjectId};
use serde::{Deserialize, Serialize};

use crate::wire;

/// A Project as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectInfo {
    /// The Project.
    #[serde(with = "wire::id")]
    pub id: ProjectId,
    /// Its name.
    pub name: String,
    /// The Folders every Task in it gets, in the order they were attached.
    pub folders: Vec<PathBuf>,
}

/// Where a Task's own directories are, for the client to open in the
/// file manager. Both exist: the daemon makes them when they don't.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskDirectories {
    /// The Task's Scratch.
    pub scratch: PathBuf,
    /// Its Project's directory, where the Instructions are, when it is in
    /// a Project.
    #[serde(default)]
    pub project: Option<PathBuf>,
}

/// A file a Task created or changed: one line of its file list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OutputInfo {
    /// Where the file is.
    pub path: PathBuf,
    /// Whether the Task made the file or changed one that was there.
    #[serde(with = "wire::output_change")]
    pub change: OutputChange,
    /// Whether it is a Work file, in a hidden folder or one a package
    /// manager fills, rather than an Output the user is shown.
    #[serde(default)]
    pub work_file: bool,
}
