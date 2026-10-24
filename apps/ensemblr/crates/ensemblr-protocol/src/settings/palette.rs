//! The command palette's matches from the daemon (phase 15 §1.8): ids,
//! scores and matched positions only, as the app has every label already.
//! Commands are matched in the app.

use ensemblr_core::{ProjectId, SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

/// What a hit matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchedOn {
    /// Its name.
    Name,
    /// A Workspace's branch.
    Branch,
    /// A file's path.
    Path,
}

/// One match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit<T> {
    /// What matched: an id, or a file's path relative to its Workspace.
    pub id: T,
    /// How well; higher is better.
    pub score: u32,
    /// The matched characters' positions in what matched, by character.
    pub positions: Vec<u32>,
    /// What matched.
    pub on: MatchedOn,
}

/// Where the Workspace's file index stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FilesIndex {
    /// No Workspace was named.
    NoWorkspace,
    /// It is being built; files match once it is.
    Building,
    /// It is ready.
    Ready {
        /// How many files it holds.
        count: u32,
    },
    /// The Workspace's worktree can't be read.
    Unavailable,
}

/// The palette's matches for one query, each group best first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteResults {
    /// The query's number.
    pub seq: u32,
    /// Workspaces, by name or branch.
    pub workspaces: Vec<Hit<WorkspaceId>>,
    /// Projects, by name.
    pub projects: Vec<Hit<ProjectId>>,
    /// Sessions, by name.
    pub sessions: Vec<Hit<SessionId>>,
    /// The Workspace's files, by path.
    pub files: Vec<Hit<String>>,
    /// Where its file index stands.
    pub files_index: FilesIndex,
}
