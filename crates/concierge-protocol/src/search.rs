//! What a search over the Tasks' history answers with.

use concierge_core::TaskId;
use serde::{Deserialize, Serialize};

use crate::task::EntryId;
use crate::wire;

/// One match of a search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    /// The Task the match is in.
    #[serde(with = "wire::id")]
    pub task: TaskId,
    /// The history entry that matched.
    pub entry: EntryId,
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The text around the match, with the matching words picked out.
    pub snippet: Vec<SnippetPart>,
}

/// A piece of a search snippet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "text", rename_all = "snake_case")]
pub enum SnippetPart {
    /// Text around the match. An ellipsis marks text left out.
    Text(String),
    /// A word that matched the search.
    Match(String),
}
