//! Why a request failed.

use ensemblr_base::ClaudeSignInFailure;
use serde::{Deserialize, Serialize};

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct Failure {
    /// What kind of failure it is, for a client that reacts to it.
    pub kind: FailureKind,
    /// What went wrong, in words a person can act on.
    pub message: String,
    /// Why a sign-in to Claude Code couldn't start, as data for the app to
    /// word; the message says it in English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<ClaudeSignInFailure>,
}

impl Failure {
    /// A failure of `kind` that `message` explains. Returns it.
    #[must_use]
    pub fn new(kind: FailureKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            sign_in: None,
        }
    }

    /// A sign-in to Claude Code that couldn't start for `why`. Returns the
    /// failure.
    #[must_use]
    pub fn claude_sign_in(why: ClaudeSignInFailure) -> Self {
        Self {
            kind: FailureKind::Internal,
            message: why.to_string(),
            sign_in: Some(why),
        }
    }
}

/// The kinds of [`Failure`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    /// No Task has that id.
    UnknownTask,
    /// No Project has that id.
    UnknownProject,
    /// No Automation has that id.
    UnknownAutomation,
    /// The Task has no permission request with that id waiting.
    UnknownPermissionRequest,
    /// The Task has no Questions with that id waiting.
    UnknownQuestion,
    /// This connection has no subscription with that id.
    UnknownSubscription,
    /// The Task is archived; unarchive it first.
    Archived,
    /// The request is malformed or makes no sense, such as an empty
    /// message.
    InvalidRequest,
    /// The Task's Access level is too low for the Grant. The message names
    /// the level the Grant needs.
    GrantNeedsHigherAccess,
    /// The level needs a sandbox this machine can't make. Full access
    /// still works.
    SandboxUnavailable,
    /// The message wasn't sent: the Task has Folders this Machine hasn't
    /// mapped (ADR 0065). The message lists them. Map them, or send again
    /// without them.
    UnmappedFolders,
    /// The daemon can't do that yet.
    Unsupported,
    /// The Sync server refused the request or couldn't be reached. The
    /// message says which, in words a person can act on.
    SyncServer,
    /// The code isn't the one the server mailed. It still works until it
    /// expires or is tried too often.
    WrongCode,
    /// Ensemblr can't answer on this Machine: the Bridge isn't running, or
    /// Ensemblr refused. The message says which, in words a person can act
    /// on.
    EnsemblrUnavailable,
    /// Something went wrong inside the daemon.
    Internal,
}
