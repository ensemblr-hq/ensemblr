//! Published copies of a Task, as the Task view lists them (ADR 0094).

use serde::{Deserialize, Serialize};

/// One Published copy of a Task on this Machine's Sync server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedCopy {
    /// Its id on the server, which [`Request::Unpublish`](crate::Request::Unpublish)
    /// names.
    pub id: String,
    /// Its whole address, for a browser.
    pub url: String,
    /// When it was published, in milliseconds since the Unix epoch.
    pub published: u64,
}
