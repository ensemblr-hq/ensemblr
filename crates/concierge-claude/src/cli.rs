//! The user's `claude` binary and what it says about itself.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;

use serde::Deserialize;
use tokio::process::Command;
use tokio::time;

use crate::error::{CliError, LocateError};
use crate::locate;
use crate::version::{CliVersion, TESTED_VERSIONS};

/// How long `claude --version` and `claude auth status` get.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// The user's own `claude` CLI and the `PATH` its processes run with.
///
/// The `PATH` matters as much as the binary: the MCP servers and hooks
/// Claude Code starts look up `node`, `uvx` and the rest on it, and a
/// daemon started by systemd or launchd has a far shorter one than the
/// user's terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    program: PathBuf,
    path: Option<OsString>,
}

/// Whether the user is logged in to Claude Code, by any method it supports:
/// a claude.ai login, an API key, or a cloud provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoginStatus {
    /// Claude Code can make requests.
    LoggedIn,
    /// The user needs to run `claude /login`.
    LoggedOut,
}

impl Cli {
    /// Finds `claude` the way the user's login shell would.
    ///
    /// Asks the login shell for its `PATH` and searches it, then this
    /// process's own `PATH`, then the places Claude Code's installers and
    /// Nix put it. Its processes get the login shell's `PATH`.
    ///
    /// # Errors
    ///
    /// [`LocateError::NotFound`] when none of those has an executable
    /// `claude`.
    pub async fn locate() -> Result<Self, LocateError> {
        locate::locate().await
    }

    /// A `claude` at a known path, run with this process's `PATH`.
    #[must_use]
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            path: None,
        }
    }

    pub(crate) const fn with_path(program: PathBuf, path: Option<OsString>) -> Self {
        Self { program, path }
    }

    /// The binary.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The `PATH` its processes get, or `None` for this process's own.
    #[must_use]
    pub fn path(&self) -> Option<&OsString> {
        self.path.as_ref()
    }

    /// A command that runs the binary with the right `PATH`.
    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        command
    }

    /// The version `claude --version` reports.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// prints something that isn't a version.
    pub async fn version(&self) -> Result<CliVersion, CliError> {
        let output = self.probe(&["--version"]).await?;
        let text = String::from_utf8_lossy(&output.stdout);
        text.parse().map_err(|_| self.unexpected(&output))
    }

    /// The version, with a warning in the log when it's outside
    /// [`TESTED_VERSIONS`]. The daemon calls this once at startup.
    ///
    /// # Errors
    ///
    /// The same as [`Cli::version`].
    pub async fn check_version(&self) -> Result<CliVersion, CliError> {
        let version = self.version().await?;
        if !version.is_tested() {
            tracing::warn!(
                %version,
                tested_from = %TESTED_VERSIONS.start(),
                tested_to = %TESTED_VERSIONS.end(),
                "this Claude Code version hasn't been tested with Concierge",
            );
        }
        Ok(version)
    }

    /// Whether the user is logged in, from `claude auth status --json`.
    ///
    /// Claude Code checks its own credentials and reports only the
    /// outcome; Concierge never reads them (ADR 0001).
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// prints something this crate can't read.
    pub async fn login_status(&self) -> Result<LoginStatus, CliError> {
        let output = self.probe(&["auth", "status", "--json"]).await?;
        parse_auth_status(&output.stdout).ok_or_else(|| self.unexpected(&output))
    }

    async fn probe(&self, arguments: &[&str]) -> Result<Output, CliError> {
        let mut command = self.command();
        command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        match time::timeout(PROBE_TIMEOUT, command.output()).await {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(source)) => Err(CliError::Run {
                program: self.program.clone(),
                source,
            }),
            Err(_) => Err(CliError::Timeout {
                program: self.program.clone(),
                after: PROBE_TIMEOUT,
            }),
        }
    }

    fn unexpected(&self, output: &Output) -> CliError {
        let mut printed = String::from_utf8_lossy(&output.stdout).into_owned();
        printed.push_str(&String::from_utf8_lossy(&output.stderr));
        CliError::Unexpected {
            program: self.program.clone(),
            output: printed.trim().to_owned(),
        }
    }
}

/// Reads `claude auth status --json`. It exits non-zero when logged out, so
/// only its output counts.
fn parse_auth_status(stdout: &[u8]) -> Option<LoginStatus> {
    #[derive(Deserialize)]
    struct AuthStatus {
        #[serde(rename = "loggedIn")]
        logged_in: bool,
    }

    let status: AuthStatus = serde_json::from_slice(stdout).ok()?;
    Some(if status.logged_in {
        LoginStatus::LoggedIn
    } else {
        LoginStatus::LoggedOut
    })
}

#[cfg(test)]
mod tests {
    use super::{LoginStatus, parse_auth_status};

    #[test]
    fn a_logged_out_cli_reads_as_logged_out() {
        // What Claude Code 2.1.292 prints, minus its paths.
        let stdout = br#"{"loggedIn": false, "authMethod": "none", "apiProvider": "firstParty"}"#;

        assert_eq!(parse_auth_status(stdout), Some(LoginStatus::LoggedOut));
    }

    #[test]
    fn an_api_key_or_a_cloud_provider_counts_as_logged_in() {
        for stdout in [
            br#"{"loggedIn": true, "authMethod": "api_key"}"#.as_slice(),
            br#"{"loggedIn": true, "authMethod": "third_party", "apiProvider": "bedrock"}"#,
        ] {
            assert_eq!(parse_auth_status(stdout), Some(LoginStatus::LoggedIn));
        }
    }

    #[test]
    fn output_without_a_login_state_is_not_read_as_either() {
        for stdout in [
            b"".as_slice(),
            b"Usage: claude auth",
            br#"{"authMethod": "none"}"#,
        ] {
            assert_eq!(parse_auth_status(stdout), None);
        }
    }
}
