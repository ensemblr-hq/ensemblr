//! Whether the user's `claude` can run Tasks.

use serde::{Deserialize, Serialize};

/// What the daemon found out about the user's `claude`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ClaudeStatus {
    /// `claude` is installed and logged in.
    Ready,
    /// `claude` is installed, but the user isn't logged in.
    LoggedOut,
    /// The daemon couldn't find `claude`.
    Missing,
    /// `claude` didn't say: it failed to run, or answered something
    /// unexpected.
    Unknown {
        /// What went wrong, in words a person can act on.
        message: String,
    },
}
