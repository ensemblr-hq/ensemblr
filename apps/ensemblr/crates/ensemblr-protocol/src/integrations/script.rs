//! Linear's custom script, which **Work on issue** runs.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The location and contents of Linear's custom script configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinearScriptState {
    /// The path to Linear's configuration file.
    pub path: PathBuf,
    /// What the file says to run when opening an issue.
    pub kind: LinearScriptKind,
}

/// The state of the custom script entry in Linear's configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinearScriptKind {
    /// The file or its custom script entry is missing.
    Missing,
    /// The entry runs this install's Ensemblr command.
    Ensemblr,
    /// The entry runs Ensemblr from a different path.
    OtherEnsemblr {
        /// The configured command's path.
        path: PathBuf,
    },
    /// The entry runs a different command.
    Other {
        /// The configured command's path.
        path: PathBuf,
    },
    /// The file isn't valid JSON or its custom script entry isn't an object.
    Unreadable,
}
