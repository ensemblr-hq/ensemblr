//! Where things are on this machine, as the daemon knows them.

use std::path::PathBuf;

/// The paths a Task's sandbox is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The user's home directory.
    pub home: PathBuf,
    /// The Task's Scratch. Every level can write it.
    pub scratch: PathBuf,
    /// The directory of the Task's Project, if it's in one. Every level can
    /// write it (ADR 0006).
    pub project: Option<PathBuf>,
    /// The Task's Folders, its Project's and its own. Folder access and up
    /// can write them.
    pub folders: Vec<PathBuf>,
    /// Directories no sandbox sees, except for the Scratch and the Project
    /// directory inside them: the daemon's data directory, which holds every
    /// Task's history and Scratch, and the directory of its socket.
    pub private: Vec<PathBuf>,
    /// Where the user's programs are: the directories of the login shell's
    /// `PATH` and the one `claude` itself is in. Every level can read them.
    pub programs: Vec<PathBuf>,
}
