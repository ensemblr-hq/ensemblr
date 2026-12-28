//! What can go wrong driving a Harness's program.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crate::permission::PermissionRequestId;

/// Why a `claude` process couldn't be started.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The user isn't logged in to Claude Code. The UIs offer to start
    /// `claude auth login`, which signs them in; Concierge never sees how
    /// (ADR 0001, ADR 0050).
    #[error("Sign in to Claude Code to continue, or run `claude auth login`")]
    NotLoggedIn,
    /// The working directory is missing or isn't a directory.
    #[error("can't run the agent in {}", path.display())]
    WorkingDirectory {
        /// The directory.
        path: PathBuf,
        /// What was wrong with it.
        #[source]
        source: io::Error,
    },
    /// The directory the Harness keeps the session in can't be used: it is
    /// a link or a file, such as one a sandboxed Task left in its place, or
    /// it couldn't be made.
    #[error("can't keep the session in {}", path.display())]
    SessionDirectory {
        /// The directory.
        path: PathBuf,
        /// What was wrong with it.
        #[source]
        source: io::Error,
    },
    /// The program couldn't be run at all.
    #[error("couldn't run {}", program.display())]
    Spawn {
        /// The program.
        program: PathBuf,
        /// Why it couldn't be run.
        #[source]
        source: io::Error,
    },
    /// The process exited before it finished starting, for example because
    /// it didn't accept its command line.
    #[error("The agent couldn't start ({})", exit_summary(*code, stderr))]
    Exited {
        /// Its exit code, or `None` if a signal ended it.
        code: Option<i32>,
        /// The end of what it wrote to stderr.
        stderr: String,
    },
    /// The process started but didn't answer the protocol handshake.
    #[error("the agent didn't finish starting")]
    Handshake(#[source] SessionError),
    /// The Harness can't branch a session ([`Backend::branch`](crate::Backend::branch)).
    #[error("this Harness can't branch a session")]
    BranchUnsupported,
}

/// How a process ended, for a person: its exit `code`, or that a signal
/// stopped it, then the last line of `stderr` when there is one.
#[must_use]
pub fn exit_summary(code: Option<i32>, stderr: &str) -> String {
    let code = code.map_or_else(
        || "stopped by a signal".to_owned(),
        |code| format!("exit code {code}"),
    );
    match stderr.trim().lines().last() {
        Some(line) => format!("{code}: {line}"),
        None => code,
    }
}

/// Why a running session couldn't do what was asked.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The process has exited or closed its pipes.
    #[error("The agent stopped. Send a message to start it again")]
    Exited,
    /// A user's message was written and the process went before answering:
    /// it may have arrived, so it must not be sent again.
    #[error("The agent stopped before it answered. Your message may have reached it")]
    Unanswered,
    /// Claude Code turned a control request down.
    #[error("the agent turned the request down: {0}")]
    Refused(String),
    /// Claude Code didn't answer a control request in time.
    #[error("the agent didn't answer within {} seconds", .0.as_secs())]
    Timeout(Duration),
    /// A replacement now owns the background task ID.
    #[error("This background run is gone")]
    BackgroundRunGone,
    /// No permission request with this id is waiting: it was answered
    /// already, or Claude Code withdrew it.
    #[error("This request isn't waiting for an answer anymore ({0})")]
    UnknownPermissionRequest(PermissionRequestId),
    /// Writing to the process failed.
    #[error("The agent stopped responding. Send a message to try again ({0})")]
    Write(io::Error),
    /// Waiting for the process to exit failed.
    #[error("The agent stopped responding. Send a message to try again ({0})")]
    Wait(io::Error),
    /// A model name that can't be one: empty, too long, or with whitespace
    /// or control characters in it.
    #[error("{0:?} isn't a model name")]
    InvalidModel(String),
}

impl SessionError {
    /// Reads the failure of a wait for the answer to a written message:
    /// [`SessionError::Exited`] there becomes [`SessionError::Unanswered`],
    /// and `self` is returned otherwise. Never apply it to the write itself,
    /// whose failure proves the message wasn't sent.
    #[must_use]
    pub fn after_write(self) -> Self {
        match self {
            Self::Exited => Self::Unanswered,
            other => other,
        }
    }
}

/// Why a Harness's CLI, such as `claude`, couldn't be found, or
/// [`locate_program`](crate::locate_program) no program of the name it was
/// given.
#[derive(Debug, thiserror::Error)]
pub enum LocateError {
    /// No executable of the name in any directory searched.
    #[error("couldn't find {program} in {} directories", searched.len())]
    NotFound {
        /// The program's name, such as `claude`.
        program: String,
        /// Every directory searched, in order.
        searched: Vec<PathBuf>,
    },
}

/// Why asking the CLI about itself (its version, its login) failed.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// The program couldn't be run.
    #[error("couldn't run {}", program.display())]
    Run {
        /// The program.
        program: PathBuf,
        /// Why it couldn't be run.
        #[source]
        source: io::Error,
    },
    /// The program didn't finish in time.
    #[error("{} didn't answer within {} seconds", program.display(), after.as_secs())]
    Timeout {
        /// The program.
        program: PathBuf,
        /// How long it was given.
        after: Duration,
    },
    /// The program printed something this crate can't read.
    #[error("{} printed something unexpected: {output}", program.display())]
    Unexpected {
        /// The program.
        program: PathBuf,
        /// What it printed.
        output: String,
    },
}

#[cfg(test)]
mod tests {
    use super::StartError;

    #[test]
    fn an_early_exit_names_its_code_and_the_last_line_of_stderr() {
        let error = StartError::Exited {
            code: Some(1),
            stderr: "warming up\nerror: unknown option '--frobnicate'\n".to_owned(),
        };

        assert_eq!(
            error.to_string(),
            "The agent couldn't start (exit code 1: error: unknown option '--frobnicate')"
        );
    }

    #[test]
    fn an_early_exit_by_signal_with_no_stderr_says_so() {
        let error = StartError::Exited {
            code: None,
            stderr: String::new(),
        };

        assert_eq!(
            error.to_string(),
            "The agent couldn't start (stopped by a signal)"
        );
    }
}
