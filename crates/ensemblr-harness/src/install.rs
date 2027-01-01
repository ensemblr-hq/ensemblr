//! Installing a Harness's program on macOS, the two ways a vendor offers
//! without an administrator password (ADR 0199): its own script, piped to a
//! shell, or its Homebrew cask.
//!
//! Usage: a driver crate describes its program as an [`InstallPlan`] and
//! calls [`start_install`] with a way and an [`InstallContext`]; the
//! [`ChildRun`] it returns is the one a Sign-in returns. Nothing here runs
//! `sudo`, and nothing starts until the caller asks.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;

use crate::child_run::{ChildRun, LineSink, RunOptions};

/// How long an Install gets before it is stopped.
pub const INSTALL_TIMEOUT: Duration = Duration::from_mins(15);

/// The shell the install pipeline runs in: `set -o pipefail` needs bash,
/// and macOS has one at this path.
const PIPELINE_SHELL: &str = "/bin/bash";

/// The pipeline: `$1 -fsSL $2 | $3`, failing when `curl` fails, so a 404
/// doesn't hand the interpreter an empty script and read as success.
const PIPELINE: &str = r#"set -o pipefail; "$1" -fsSL "$2" | "$3""#;

/// Which way to install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstallWay {
    /// The vendor's script, fetched with `curl` and piped to a shell.
    Script,
    /// The vendor's Homebrew cask, when Homebrew is found.
    Homebrew,
}

/// What differs between programs: where their script is and what installs
/// them through Homebrew.
#[derive(Debug, Clone, Copy)]
pub struct InstallPlan {
    /// The script's address.
    pub script_url: &'static str,
    /// The interpreter the script is piped to: `/bin/bash` or `/bin/sh`.
    pub interpreter: &'static str,
    /// Variables the script runs with, such as `CODEX_NON_INTERACTIVE=1`.
    pub script_env: &'static [(&'static str, &'static str)],
    /// The Homebrew cask.
    pub cask: &'static str,
}

impl InstallPlan {
    /// The command a person would type for `way`, to show and to copy:
    /// `curl -fsSL <url> | bash`, or `brew install --cask <cask>`.
    #[must_use]
    pub fn command_line(&self, way: InstallWay) -> String {
        match way {
            InstallWay::Script => {
                let shell = self
                    .interpreter
                    .rsplit('/')
                    .next()
                    .unwrap_or(self.interpreter);
                format!("curl -fsSL {} | {shell}", self.script_url)
            }
            InstallWay::Homebrew => format!("brew install --cask {}", self.cask),
        }
    }

    /// The way that updates `program`, its resolved executable path, where it
    /// is: Homebrew's for one under `Caskroom/<cask>`, otherwise the vendor's
    /// script, which would leave Homebrew's as it is and put a second beside it.
    #[must_use]
    pub fn update_way(&self, program: &Path) -> InstallWay {
        let cask = Path::new("Caskroom").join(self.cask);
        if program.ancestors().any(|path| path.ends_with(&cask)) {
            InstallWay::Homebrew
        } else {
            InstallWay::Script
        }
    }
}

/// Where an install runs, so a test can point it at a temp home and fake
/// programs.
#[derive(Debug, Clone)]
pub struct InstallContext {
    /// The `HOME` the installer sees: its binaries land in `.local/bin`
    /// under it.
    pub home: PathBuf,
    /// The `PATH` it runs with.
    pub path: OsString,
    /// `curl`.
    pub curl: PathBuf,
    /// Homebrew's `brew`, when it was found (see [`crate::find_brew`]).
    pub brew: Option<PathBuf>,
}

impl InstallContext {
    /// An install at `home`, with `path` and the system's `curl`, without
    /// Homebrew.
    #[must_use]
    pub fn new(home: impl Into<PathBuf>, path: impl Into<OsString>) -> Self {
        Self {
            home: home.into(),
            path: path.into(),
            curl: PathBuf::from("/usr/bin/curl"),
            brew: None,
        }
    }

    /// With Homebrew's `brew` at `brew`.
    #[must_use]
    pub fn with_brew(mut self, brew: impl Into<PathBuf>) -> Self {
        self.brew = Some(brew.into());
        self
    }

    /// With `curl` at `curl`.
    #[must_use]
    pub fn with_curl(mut self, curl: impl Into<PathBuf>) -> Self {
        self.curl = curl.into();
        self
    }
}

/// Why an Install didn't start.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    /// Homebrew was asked for and wasn't found.
    #[error("Homebrew isn't installed")]
    NoHomebrew,
    /// The program couldn't be started.
    #[error("couldn't start the installer: {0}")]
    Start(#[from] std::io::Error),
}

/// The command for `way`, not yet started, without this process's
/// `ENSEMBLR_*` variables or the AppImage runtime's. `plan` says what to
/// install, and `context` where.
///
/// # Errors
///
/// [`InstallError::NoHomebrew`] for [`InstallWay::Homebrew`] without a
/// `brew` in `context`.
pub fn install_command(
    plan: &InstallPlan,
    way: InstallWay,
    context: &InstallContext,
) -> Result<Command, InstallError> {
    let mut command = match way {
        InstallWay::Script => {
            let mut command = Command::new(PIPELINE_SHELL);
            command
                .args(["-c", PIPELINE, "install"])
                .arg(&context.curl)
                .arg(plan.script_url)
                .arg(plan.interpreter)
                .envs(plan.script_env.iter().copied());
            command
        }
        InstallWay::Homebrew => {
            let brew = context.brew.as_ref().ok_or(InstallError::NoHomebrew)?;
            let mut command = Command::new(brew);
            command.args(["install", "--cask", plan.cask]);
            command
        }
    };
    without_inherited_ensemblr(&mut command);
    ensemblr_base::appimage::scrub(command.as_std_mut());
    command
        .env("HOME", &context.home)
        .env("PATH", &context.path);
    Ok(command)
}

/// Removes every inherited `ENSEMBLR_*` variable from `command`'s
/// environment, as the daemon does for every process it starts: a script
/// fetched from the network mustn't see what the daemon was started with.
pub fn without_inherited_ensemblr(command: &mut Command) {
    remove_ensemblr(command, std::env::vars_os().map(|(name, _)| name));
}

/// Removes those of `names` that start with `ENSEMBLR_` from `command`.
fn remove_ensemblr(command: &mut Command, names: impl IntoIterator<Item = OsString>) {
    for name in names {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
}

/// Starts the Install for `way`, waiting up to [`INSTALL_TIMEOUT`], in a
/// process group of its own that stopping the run ends. `on_line` hears
/// what it prints.
///
/// # Errors
///
/// [`InstallError::NoHomebrew`], or [`InstallError::Start`] when the
/// program can't be started.
pub fn start_install(
    plan: &InstallPlan,
    way: InstallWay,
    context: &InstallContext,
    on_line: Option<LineSink>,
) -> Result<ChildRun, InstallError> {
    let mut command = install_command(plan, way, context)?;
    let mut options = RunOptions::new(INSTALL_TIMEOUT).keeping(200).in_own_group();
    if let Some(sink) = on_line {
        options = options.on_line(sink);
    }
    Ok(ChildRun::start(&mut command, options)?)
}

#[cfg(test)]
mod tests;
