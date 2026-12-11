//! Starting phase 10's `git` and `gh` commands (step 0), through phase 4's
//! `git::cli::git` and `spawn::command`: no inherited `ENSEMBLR_*`, no
//! prompt, nothing on standard input, `GH_PROMPT_DISABLED=1`, and no token
//! ever stored (Ensemblr 0.2 ADR 0013). What a command's exit and error
//! output mean is the caller's to read.

use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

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

/// Runs `git args` in `dir` as [`git`] does, with `input` on its standard
/// input: a path list too long for argv goes there.
///
/// # Errors
///
/// [`ReviewFailure::Git`] with no status when `git` can't be started.
pub(crate) async fn git_fed<I, S>(
    config: &Config,
    dir: &Path,
    args: I,
    input: Vec<u8>,
    command: ReviewGit,
) -> Result<Ran, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut started = cli::git(config, dir, &[]);
    started.args(args);
    let output = cli::fed(started, input).await.map_err(|error| {
        tracing::warn!(%error, ?command, "couldn't run git");
        Failure::Review(ReviewFailure::Git {
            command,
            status: None,
        })
    })?;
    Ok(Ran {
        status: output.status.code(),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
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
    let patience = if reads(command) {
        READ_PATIENCE
    } else {
        GH_PATIENCE
    };
    gh_ran_within(config, dir, args, patience)
        .await
        .map_err(|error| {
            tracing::warn!(%error, ?command, gh = %config.gh.display(), "couldn't start gh");
            Failure::GhUnavailable
        })
}

/// Whether `command` only reads: a stalled read is given up on sooner than a
/// write, which may still be doing its work on GitHub.
fn reads(command: ReviewGh) -> bool {
    matches!(
        command,
        ReviewGh::PrView
            | ReviewGh::PrChecks
            | ReviewGh::ApiGraphql
            | ReviewGh::ApiDeployments
            | ReviewGh::RepoView
    )
}

/// How long `gh` gets before it is killed: a stalled network would otherwise
/// hold a shared `gh` permit, and with it every PR monitor, for good.
const GH_PATIENCE: Duration = Duration::from_mins(2);

/// How long a read of GitHub gets before it is killed (ADR 0241): a read
/// that takes longer than this is stuck, and the next poll asks again.
pub(crate) const READ_PATIENCE: Duration = Duration::from_secs(45);

/// Runs `gh args`, in `dir` if given, giving up after [`GH_PATIENCE`].
///
/// # Errors
///
/// The I/O error when `gh` can't be started.
pub(crate) async fn gh_ran<I, S>(
    config: &Config,
    dir: Option<&Path>,
    args: I,
) -> std::io::Result<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    gh_ran_within(config, dir, args, GH_PATIENCE).await
}

/// Runs `args` through `config`'s gh in optional checkout `dir`, with deadline
/// `patience`; scopes environment tokens to the resolved authority and returns output.
///
/// # Errors
///
/// The I/O error when `gh` can't be started.
pub(crate) async fn gh_ran_within<I, S>(
    config: &Config,
    dir: Option<&Path>,
    args: I,
    patience: Duration,
) -> std::io::Result<Ran>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let args: Vec<std::ffi::OsString> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_owned())
        .collect();
    let target = github_target(config, dir, &args).await;
    let mut started = spawn::command(config, &config.gh);
    crate::gh::scope_tokens(config, &mut started, target.as_deref());
    started.args(args);
    if let Some(dir) = dir {
        started.current_dir(dir);
    }
    with_patience(patience, started).await
}

/// Resolves `args`' GitHub authority, reading `dir`'s origin only for checkout
/// calls. Uses `config` for git and the default host; returns no host when an
/// address cannot be classified, so environment tokens cannot cross SSH aliases.
async fn github_target(
    config: &Config,
    dir: Option<&Path>,
    args: &[std::ffi::OsString],
) -> Option<String> {
    let mut default_host = std::env::var("GH_HOST").unwrap_or_else(|_| "github.com".to_owned());
    config.login.for_each(|name, value| {
        if name == "GH_HOST" {
            value.clone_into(&mut default_host);
        }
    });
    if let Some(pair) = args.windows(2).find(|pair| pair[0] == "--hostname") {
        return pair[1].to_str().map(str::to_owned);
    }
    if let Some(pair) = args
        .windows(2)
        .find(|pair| pair[0] == "--repo" || pair[0] == "-R")
    {
        let repo = pair[1].to_str()?;
        return Some(
            ensemblr_core::project_key::authority_and_path(repo)
                .map_or(default_host.clone(), |(host, _)| host),
        );
    }
    if args
        .first()
        .is_some_and(|arg| arg == "api" || arg == "auth")
        || dir.is_none()
    {
        return Some(default_host);
    }
    let dir = dir?;
    let output = cli::git(config, dir, &[])
        .args(["remote", "get-url", "origin"])
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let address = String::from_utf8(output.stdout).ok()?;
    ensemblr_core::project_key::authority_and_path(address.trim()).map(|(host, _)| host)
}

/// Runs `command`; past `patience` it is dropped (which kills it) and answers
/// as a signal-ended run.
async fn with_patience(patience: Duration, command: Command) -> std::io::Result<Ran> {
    tokio::time::timeout(patience, output(command))
        .await
        .unwrap_or_else(|_| {
            tracing::warn!(?patience, "gh ran out of time");
            Ok(Ran {
                status: None,
                stdout: Vec::new(),
                stderr: "gh ran out of time".into(),
            })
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

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// Verifies GitHub processes with an explicit target cannot inherit another host's token.
    #[tokio::test]
    async fn github_tokens_never_cross_authorities() {
        use std::os::unix::fs::PermissionsExt as _;
        let temp = tempfile::tempdir().unwrap();
        let gh = temp.path().join("gh");
        std::fs::write(&gh, "#!/bin/sh\nprintf '%s' \"${GH_TOKEN-unset}\"\n").unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = Config {
            gh,
            ..Config::new(ensemblr_core::paths::Places::under(temp.path()))
        }
        .with_login_environment(vec![
            ("GH_HOST".into(), "github.com".into()),
            ("GH_TOKEN".into(), "fake-token".into()),
        ]);
        let other = gh_ran(
            &config,
            None,
            ["api", "user", "--hostname", "other.example"],
        )
        .await
        .unwrap();
        assert_eq!(other.stdout, b"unset");
        let own = gh_ran(&config, None, ["api", "user", "--hostname", "github.com"])
            .await
            .unwrap();
        assert_eq!(own.stdout, b"fake-token");
    }

    #[tokio::test]
    async fn a_command_past_its_patience_is_given_up_on() {
        let mut command = Command::new("sleep");
        command.arg("5").kill_on_drop(true);
        let started = Instant::now();
        let ran = with_patience(Duration::from_millis(100), command)
            .await
            .unwrap();
        assert_eq!(ran.status, None);
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
