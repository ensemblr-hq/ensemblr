//! Projects and the files Tasks made, as clients see them.

use std::path::PathBuf;

use concierge_core::{OutputChange, ProjectId, TaskId};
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

/// An Output of one of a Project's Tasks: one line of the Project's file
/// list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectOutput {
    /// The Task that made or changed it.
    #[serde(with = "wire::id")]
    pub task: TaskId,
    /// Where the file is.
    pub path: PathBuf,
    /// Whether the Task made the file or changed one that was there.
    #[serde(with = "wire::output_change")]
    pub change: OutputChange,
    /// When the file last changed on disk, in milliseconds since the Unix
    /// epoch, or `None` when the daemon couldn't tell.
    #[serde(default)]
    pub modified: Option<u64>,
}

/// The start of a Project's Instructions, for a client to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionsPreview {
    /// The text, empty when the file is empty or isn't there yet. A file
    /// that isn't UTF-8 has its odd bytes replaced.
    pub text: String,
    /// Whether the file goes on past `text`.
    #[serde(default)]
    pub truncated: bool,
}

/// A Project's Memory: the files Claude Code keeps for the Project's
/// directory, which every Task in it shares (ADR 0006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMemory {
    /// The directory Claude Code keeps them in. It doesn't exist until
    /// Claude first saves something there.
    pub directory: PathBuf,
    /// Its files: the index, `MEMORY.md`, first, then the rest by name.
    pub files: Vec<MemoryFile>,
}

/// One file of a Project's Memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryFile {
    /// Where it is.
    pub path: PathBuf,
    /// What it is about, from the `description:` line Claude Code writes at
    /// its top, when it has one.
    #[serde(default)]
    pub description: Option<String>,
    /// When it last changed, in milliseconds since the Unix epoch, or
    /// `None` when the daemon couldn't tell.
    #[serde(default)]
    pub modified: Option<u64>,
}
