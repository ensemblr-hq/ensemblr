//! Asking a Harness's CLI about itself: its version, whether the user is
//! signed in.

use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use tokio::process::Command;
use tokio::time;

use crate::error::CliError;

/// How long a Harness's CLI gets to answer a question about itself, such as
/// `claude --version` or `claude auth status`.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// Whether the user is logged in to a Harness, by any method it supports:
/// for Claude Code a claude.ai login, an API key, or a cloud provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoginStatus {
    /// The Harness can make requests.
    LoggedIn,
    /// The user needs to sign in.
    LoggedOut,
}

/// Runs `command`, a Harness's CLI `program` asked about itself such as
/// its version, without stdin and for at most 30 seconds, and returns what
/// it printed.
///
/// # Errors
///
/// [`CliError::Run`] when it can't be run, [`CliError::Timeout`] when it
/// takes too long.
pub async fn probe(mut command: Command, program: &Path) -> Result<Output, CliError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    match time::timeout(PROBE_TIMEOUT, command.output()).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(source)) => Err(CliError::Run {
            program: program.to_owned(),
            source,
        }),
        Err(_) => Err(CliError::Timeout {
            program: program.to_owned(),
            after: PROBE_TIMEOUT,
        }),
    }
}

impl CliError {
    /// `program` printed `output`, which isn't what was asked for.
    #[must_use]
    pub fn unexpected(program: &Path, output: &Output) -> Self {
        let mut printed = String::from_utf8_lossy(&output.stdout).into_owned();
        printed.push_str(&String::from_utf8_lossy(&output.stderr));
        Self::Unexpected {
            program: program.to_owned(),
            output: printed.trim().to_owned(),
        }
    }
}
