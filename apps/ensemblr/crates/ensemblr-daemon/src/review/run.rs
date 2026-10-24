//! Starting phase 10's `git` and `gh` commands (step 0), through phase 4's
//! `git::cli::git` and `spawn::command`: no inherited `ENSEMBLR_*`, no
//! prompt, nothing on standard input, `GH_PROMPT_DISABLED=1`, and no token
//! ever stored (Ensemblr 0.2 ADR 0013). What a command's exit and error
//! output mean is the caller's to read.
#![expect(
    dead_code,
    reason = "step 0: Builders A and B start their commands here; the last to use one deletes this"
)]

use std::ffi::OsStr;
use std::path::Path;

use ensemblr_protocol::{Failure, ReviewFailure, ReviewGh, ReviewGit};
use tokio::process::Command;

use crate::config::Config;
use crate::git::cli;
use crate::spawn;

/// How a command ended.
#[derive(Debug)]
pub(crate) struct Ran {
    /// Its exit status; `None` when a signal ended it.
    pub(crate) status: Option<i32>,
    /// What it printed.
    pub(crate) stdout: Vec<u8>,
    /// What it printed on its error output.
    pub(crate) stderr: String,
}

impl Ran {
    /// Whether it exited 0.
    pub(crate) const fn succeeded(&self) -> bool {
        matches!(self.status, Some(0))
    }

    /// The first line of its error output that says anything.
    pub(crate) fn first_error_line(&self) -> Option<&str> {
        self.stderr
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
    }
}

/// Runs `git args` in `dir`; a `git` that won't start fails as `command`.
///
/// # Errors
///
/// [`ReviewFailure::Git`] with no status when `git` can't be started.
pub(crate) async fn git<I, S>(
    config: &Config,
    dir: &Path,
    args: I,
    command: ReviewGit,
) -> Result<Ran, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut started = cli::git(config, dir, &[]);
    started.args(args);
    output(started).await.map_err(|error| {
        tracing::warn!(%error, ?command, "couldn't start git");
        Failure::Review(ReviewFailure::Git {
            command,
            status: None,
        })
    })
}

/// Runs `gh args`, in `dir` if given.
///
/// # Errors
///
/// [`Failure::GhUnavailable`] when `gh` can't be started.
pub(crate) async fn gh<I, S>(
    config: &Config,
    dir: Option<&Path>,
    args: I,
    command: ReviewGh,
) -> Result<Ran, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut started = spawn::command(config, &config.gh);
    started.args(args);
    if let Some(dir) = dir {
        started.current_dir(dir);
    }
    output(started).await.map_err(|error| {
        tracing::warn!(%error, ?command, gh = %config.gh.display(), "couldn't start gh");
        Failure::GhUnavailable
    })
}

async fn output(mut command: Command) -> std::io::Result<Ran> {
    let output = command.output().await?;
    Ok(Ran {
        status: output.status.code(),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}
