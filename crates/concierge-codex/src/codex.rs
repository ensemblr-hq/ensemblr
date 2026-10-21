//! The user's `codex` binary and what it says about itself.

use std::ffi::OsString;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::Output;

use concierge_claude::{CliError, CliVersion, LocateError, Located, LoginStatus, Wrapper};
use tokio::process::Command;

/// The binary's name.
const PROGRAM: &str = "codex";

/// The oldest Codex release Concierge supports: the first it was checked
/// against.
pub const OLDEST_SUPPORTED: CliVersion = CliVersion::new(0, 163, 0);

/// The releases app-server was checked against: codex-cli 0.163.x. Move it
/// when the fixtures and the live smoke test move to a newer Codex.
pub const TESTED_VERSIONS: RangeInclusive<CliVersion> =
    OLDEST_SUPPORTED..=CliVersion::new(0, 163, u32::MAX);

/// The user's own `codex` CLI and the environment its processes run with:
/// the login shell's, as for `claude` (see [`concierge_claude::Cli`]).
///
/// The variables can be secrets, so `Debug` prints only their names.
#[derive(Clone, PartialEq, Eq)]
pub struct Codex {
    program: PathBuf,
    environment: Vec<(OsString, OsString)>,
}

impl fmt::Debug for Codex {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Codex")
            .field("program", &self.program)
            .field("environment", &names)
            .finish()
    }
}

impl Codex {
    /// Finds `codex` the way the user's login shell would, as
    /// [`Cli::locate`](concierge_claude::Cli::locate) finds `claude`.
    ///
    /// # Errors
    ///
    /// [`LocateError::NotFound`] when no directory searched has an
    /// executable `codex`.
    pub async fn locate() -> Result<Self, LocateError> {
        let Located {
            program,
            environment,
        } = concierge_claude::locate_program(PROGRAM).await?;
        Ok(Self {
            program,
            environment,
        })
    }

    /// A `codex` at a known path, run with this process's own environment.
    #[must_use]
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            environment: Vec::new(),
        }
    }

    /// The binary.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The `CODEX_HOME` the login shell gives its processes, where Codex
    /// keeps its settings, sign-in and threads, or `None` when the shell
    /// sets none and Codex uses `~/.codex`.
    #[must_use]
    pub fn home_directory(&self) -> Option<&OsString> {
        self.environment
            .iter()
            .find_map(|(name, value)| (name == "CODEX_HOME").then_some(value))
    }

    /// A command that runs the binary through `wrapper`, when there is one,
    /// with the right environment and the wrapper's variables on top.
    /// Arguments added to it go to `codex`.
    pub(crate) fn command_through(&self, wrapper: Option<&Wrapper>) -> Command {
        let mut command = match wrapper {
            Some(wrapper) => {
                let mut command = Command::new(&wrapper.program);
                command.args(&wrapper.arguments).arg(&self.program);
                command
            }
            None => Command::new(&self.program),
        };
        command.envs(self.environment.iter().map(|(name, value)| (name, value)));
        if let Some(wrapper) = wrapper {
            command.envs(
                wrapper
                    .environment
                    .iter()
                    .map(|(name, value)| (name, value)),
            );
        }
        command
    }

    /// The version `codex --version` reports, such as `codex-cli 0.163.0`.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// prints something that isn't a version.
    pub async fn version(&self) -> Result<CliVersion, CliError> {
        let output = self.probe(&["--version"]).await?;
        parse_version(&String::from_utf8_lossy(&output.stdout))
            .ok_or_else(|| self.unexpected(&output))
    }

    /// The version, with a warning in the log when it's outside
    /// [`TESTED_VERSIONS`].
    ///
    /// # Errors
    ///
    /// The same as [`Codex::version`].
    pub async fn check_version(&self) -> Result<CliVersion, CliError> {
        let version = self.version().await?;
        if !TESTED_VERSIONS.contains(&version) {
            tracing::warn!(
                %version,
                tested_from = %TESTED_VERSIONS.start(),
                "this Codex version hasn't been tested with Concierge",
            );
        }
        Ok(version)
    }

    /// Whether the user is signed in to Codex, from `codex login status`,
    /// which exits 0 when they are and 1 when they aren't. Codex checks
    /// its own credentials; Concierge never reads them (ADR 0001).
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// exits any other way.
    pub async fn login_status(&self) -> Result<LoginStatus, CliError> {
        let output = self.probe(&["login", "status"]).await?;
        match output.status.code() {
            Some(0) => Ok(LoginStatus::LoggedIn),
            Some(1) => Ok(LoginStatus::LoggedOut),
            _ => Err(self.unexpected(&output)),
        }
    }

    async fn probe(&self, arguments: &[&str]) -> Result<Output, CliError> {
        let mut command = self.command_through(None);
        command.args(arguments);
        concierge_claude::probe(command, &self.program).await
    }

    fn unexpected(&self, output: &Output) -> CliError {
        CliError::unexpected(&self.program, output)
    }
}

/// The version in `codex --version`'s output: its last word, as in
/// `codex-cli 0.163.0`.
fn parse_version(text: &str) -> Option<CliVersion> {
    text.split_whitespace().last()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use concierge_claude::{CliVersion, LoginStatus};

    use super::{Codex, TESTED_VERSIONS, parse_version};

    #[test]
    fn the_version_is_the_last_word_codex_prints() {
        assert_eq!(
            parse_version("codex-cli 0.163.0\n"),
            Some(CliVersion::new(0, 163, 0))
        );
        assert_eq!(parse_version("codex-cli\n"), None);
        assert!(TESTED_VERSIONS.contains(&CliVersion::new(0, 163, 4)));
        assert!(!TESTED_VERSIONS.contains(&CliVersion::new(0, 164, 0)));
    }

    /// A fake `codex` that answers `login status` with `code`.
    fn fake_codex(directory: &std::path::Path, code: i32) -> Codex {
        let path = directory.join("codex");
        fs::write(
            &path,
            format!("#!/bin/sh\necho 'codex-cli 0.163.0'\nexit {code}\n"),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Codex::at(path)
    }

    #[tokio::test]
    async fn the_sign_in_comes_from_the_exit_code_of_login_status() {
        let directory = tempfile::tempdir().unwrap();

        let signed_in = fake_codex(directory.path(), 0);
        assert_eq!(
            signed_in.login_status().await.unwrap(),
            LoginStatus::LoggedIn
        );
        assert_eq!(
            signed_in.version().await.unwrap(),
            CliVersion::new(0, 163, 0)
        );

        let other = tempfile::tempdir().unwrap();
        let signed_out = fake_codex(other.path(), 1);
        assert_eq!(
            signed_out.login_status().await.unwrap(),
            LoginStatus::LoggedOut
        );

        let broken = tempfile::tempdir().unwrap();
        assert!(fake_codex(broken.path(), 2).login_status().await.is_err());
    }
}
