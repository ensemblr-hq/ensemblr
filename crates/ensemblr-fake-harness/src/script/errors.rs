//! Script spellings for Harness events and failed opens.

use std::{io, path::Path, time::Duration};

use ensemblr_harness::{
    CompactionPhase, Event, FailureKind, HarnessWarningSource, LimitKind, SessionError, StartError,
    SystemMessage,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(remote = "FailureKind", rename_all = "snake_case")]
pub(super) enum Kind {
    NotSignedIn,
    AccountBlocked,
    Billing,
    RateLimit,
    ProviderUnavailable,
    Disconnected,
    InvalidRequest,
    ModelUnavailable,
    ContextFull,
    Limit(#[serde(with = "Limit")] LimitKind),
    Refusal,
    Cancelled { by_hook: bool },
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(remote = "LimitKind", rename_all = "snake_case")]
enum Limit {
    Output,
    Turns,
    Spend,
    Attempts,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Compaction {
    Started,
    Completed,
    Failed,
    Cancelled,
}

impl Compaction {
    /// Returns the neutral event for this phase, with `text` on failure.
    pub(super) fn event(self, text: Option<String>) -> Event {
        match self {
            Self::Started => Event::Compaction(CompactionPhase::Started),
            Self::Failed => Event::Compaction(CompactionPhase::Failed { text }),
            Self::Cancelled => Event::Compaction(CompactionPhase::Cancelled),
            Self::Completed => Event::System(SystemMessage {
                subtype: "compact_boundary".into(),
                extra: serde_json::Map::new(),
            }),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(remote = "HarnessWarningSource", rename_all = "snake_case")]
pub(super) enum Source {
    Hook,
    Extension,
    Config,
    Harness,
}

/// An error returned only when starting a new Session.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "cause", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum StartupFailure {
    Unknown,
    NotSignedIn,
    Directory { stderr: String },
    Program { stderr: String },
    Unready { exit: Option<i32>, stderr: String },
    Handshake { stderr: String },
}

impl StartupFailure {
    /// Returns the launch error, using `directory` for a directory failure.
    pub(crate) fn error(&self, directory: &Path) -> StartError {
        match self {
            Self::Unknown => StartError::BranchUnsupported,
            Self::NotSignedIn => StartError::NotLoggedIn,
            Self::Directory { stderr } => StartError::WorkingDirectory {
                path: directory.to_path_buf(),
                source: io::Error::other(stderr.clone()),
            },
            Self::Program { stderr } => StartError::Spawn {
                program: "fake".into(),
                source: io::Error::other(stderr.clone()),
            },
            Self::Unready { exit, stderr } => StartError::Exited {
                code: *exit,
                stderr: stderr.clone(),
            },
            Self::Handshake { stderr } => {
                StartError::Handshake(SessionError::Refused(stderr.clone()))
            }
        }
    }
}

/// An error returned only when resuming a Session.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "cause", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ResumeFailure {
    NotFound { stderr: String },
    Refused { stderr: String },
}

impl ResumeFailure {
    /// Returns the resume error in the form the fake backend recognizes.
    pub(crate) fn error(&self) -> StartError {
        let stderr = match self {
            Self::NotFound { stderr } => format!("{}: {stderr}", crate::NOT_FOUND),
            Self::Refused { stderr } => stderr.clone(),
        };
        StartError::Exited {
            code: Some(1),
            stderr,
        }
    }
}

/// A control request failure returned by the scripted settings setters.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "cause", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ControlFailure {
    Refused { text: String },
    Timeout { ms: u64 },
}

impl ControlFailure {
    /// Returns the scripted refusal or timeout.
    pub(crate) fn error(&self) -> SessionError {
        match self {
            Self::Refused { text } => SessionError::Refused(text.clone()),
            Self::Timeout { ms } => SessionError::Timeout(Duration::from_millis(*ms)),
        }
    }
}
