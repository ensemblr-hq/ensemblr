//! Projects and the files Tasks made, as clients see them.

use std::path::PathBuf;

use concierge_core::{AccountChoice, OutputChange, ProjectId, TaskId};
use serde::{Deserialize, Serialize};

use crate::ensemblr::EnsemblrProjectInfo;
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
    /// Those of `folders` its Tasks only read (ADR 0093). A client that
    /// doesn't know this shows every Folder read and write.
    #[serde(default)]
    pub read_only: Vec<PathBuf>,
    /// Where each of those Folders is on this Machine (ADR 0065), in the
    /// same order.
    #[serde(default)]
    pub places: Vec<FolderPlace>,
    /// The conflict files in its Instructions or Memory, as absolute paths
    /// on this Machine, such as `/home/ada/Projects/Taxes/CLAUDE.conflict-laptop.md`.
    /// A client shows a badge on the Project while there are any, and opens
    /// each file by its path.
    #[serde(default)]
    pub conflicts: Vec<PathBuf>,
    /// Where it lives (ADR 0097): its Account, or This Machine only.
    #[serde(
        default = "wire::account_choice::this_machine_only",
        with = "wire::account_choice"
    )]
    pub account: AccountChoice,
    /// The Ensemblr Projects every Task in it reaches, in the order they
    /// were linked. None from a daemon from before they could be linked.
    #[serde(default)]
    pub ensemblr_projects: Vec<EnsemblrProjectInfo>,
}

/// Where a Folder is on this Machine: Folders are attached on one Machine
/// and each Machine says where it keeps its own copy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FolderPlace {
    /// The Folder as it was attached, a path on the Machine that attached
    /// it.
    pub folder: PathBuf,
    /// Where it is on this Machine, or `None` when it isn't mapped here.
    #[serde(default)]
    pub here: Option<PathBuf>,
    /// The name of the Machine it was attached on, or `None` when that is
    /// this one.
    #[serde(default)]
    pub attached_on: Option<String>,
}

/// What a [`Request::MapFolder`](crate::Request::MapFolder) maps a Folder
/// of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FolderTarget {
    /// A Project's Folder.
    Project {
        /// The Project.
        #[serde(with = "wire::id")]
        id: ProjectId,
    },
    /// A Folder the Task attached itself.
    Task {
        /// The Task.
        #[serde(with = "wire::id")]
        id: TaskId,
    },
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
    /// The name of the Machine the file is only on: it is in a Folder not
    /// mapped here, a Scratch file too large to sync, or somewhere nothing
    /// syncs. A client shows no preview for it. `None` for a file this
    /// Machine has.
    #[serde(default)]
    pub elsewhere: Option<String>,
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
    /// The name of the Machine the file is only on, when this Machine
    /// doesn't have it (see [`OutputInfo::elsewhere`]). A client shows no
    /// preview for it, and it has no `modified`.
    #[serde(default)]
    pub elsewhere: Option<String>,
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

/// A Project's Memory: the files every Task in it reads and adds to,
/// whichever Harness it runs on (ADR 0090).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMemory {
    /// The directory the daemon keeps them in. It doesn't exist until a
    /// Task first saves something there.
    pub directory: PathBuf,
    /// Its files: the index, `MEMORY.md`, first, then the rest by name.
    pub files: Vec<MemoryFile>,
}

/// One file of a Project's Memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryFile {
    /// Where it is.
    pub path: PathBuf,
    /// What it is about, from the `description:` in its front matter,
    /// when it has one.
    #[serde(default)]
    pub description: Option<String>,
    /// When it last changed, in milliseconds since the Unix epoch, or
    /// `None` when the daemon couldn't tell.
    #[serde(default)]
    pub modified: Option<u64>,
}
