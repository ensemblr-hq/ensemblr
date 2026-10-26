//! The git plumbing Bundle parts run, through `git::cli::git` and so
//! `spawn::command` (phase 16, Builder B; plan §2.5). Every command runs
//! with `--no-optional-locks`, without the user's hooks
//! (`core.hooksPath=/dev/null`) and without automatic gc or maintenance,
//! so a part never refreshes the user's index, runs their scripts or
//! repacks their clone. A list too long for the command line (every
//! checkpoint ref of a Workspace) goes in through a file on standard
//! input.

use std::ffi::OsStr;
use std::fs::File;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use ensemblr_core::sync::{BundledRef, GitOid};
use tokio::process::Command;

use super::HandoverError;
use crate::config::Config;
use crate::git::cli;

/// What every command runs with, before its own arguments.
const QUIET: [&str; 7] = [
    "--no-optional-locks",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "gc.auto=0",
    "-c",
    "maintenance.auto=false",
];

/// How long a fetch of one commit from the remote may take.
const FETCH_PATIENCE: Duration = Duration::from_secs(30);

/// Git in one directory of a Project's clone: its root checkout or a
/// Workspace's worktree, which share refs and objects.
#[derive(Debug, Clone, Copy)]
pub(super) struct Git<'a> {
    pub(super) config: &'a Config,
    pub(super) dir: &'a Path,
}

impl Git<'_> {
    fn command<I, S>(&self, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = cli::git(self.config, self.dir, &[]);
        command
            .args(QUIET)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// Runs `command`: its output when it exits 0, else
    /// [`HandoverError::Failed`] (logged unless `quiet`).
    async fn output(mut command: Command, quiet: bool) -> Result<Vec<u8>, HandoverError> {
        let output = command.output().await.map_err(|error| {
            tracing::warn!(%error, "couldn't start git for a Bundle part");
            HandoverError::Failed("git didn't start".to_owned())
        })?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        let args: Vec<_> = command.as_std().get_args().skip(QUIET.len()).collect();
        if !quiet {
            tracing::warn!(
                ?args,
                status = ?output.status.code(),
                stderr = %String::from_utf8_lossy(&output.stderr).trim(),
                "git failed for a Bundle part"
            );
        }
        let what = args.first().map(|arg| arg.to_string_lossy().into_owned());
        Err(HandoverError::Failed(format!(
            "git {} failed",
            what.unwrap_or_default()
        )))
    }

    /// Runs `git <args>`: its output.
    pub(super) async fn run<I, S>(&self, args: I) -> Result<Vec<u8>, HandoverError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Self::output(self.command(args), false).await
    }

    /// Runs `git <args>` with the file at `input` on its standard input.
    pub(super) async fn run_with_input<I, S>(
        &self,
        args: I,
        input: &Path,
    ) -> Result<Vec<u8>, HandoverError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let file = File::open(input).map_err(|error| super::disk_failed(&error, input))?;
        let mut command = self.command(args);
        command.stdin(Stdio::from(file));
        Self::output(command, false).await
    }

    /// Whether the clone holds the object `oid`.
    pub(super) async fn has(&self, oid: &GitOid) -> bool {
        let command = self.command(["cat-file", "-e", oid.as_str()]);
        Self::output(command, true).await.is_ok()
    }

    /// The commit `revision` names, if it names one.
    pub(super) async fn resolve(&self, revision: &str) -> Option<GitOid> {
        let commit = format!("{revision}^{{commit}}");
        let command = self.command([
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &commit,
        ]);
        let out = Self::output(command, true).await.ok()?;
        GitOid::parse(String::from_utf8_lossy(&out).trim()).ok()
    }

    /// The tree of `commit`.
    pub(super) async fn tree(&self, commit: &GitOid) -> Result<GitOid, HandoverError> {
        let tree = format!("{commit}^{{tree}}");
        let out = self
            .run(["rev-parse", "--verify", "--end-of-options", &tree])
            .await?;
        GitOid::parse(String::from_utf8_lossy(&out).trim())
            .map_err(|_| HandoverError::Failed("git printed no tree".to_owned()))
    }

    /// The refs under each of `prefixes`, with their tips, sorted by name.
    pub(super) async fn refs(&self, prefixes: &[String]) -> Result<Vec<BundledRef>, HandoverError> {
        let mut args = vec![
            "for-each-ref".to_owned(),
            "--format=%(objectname) %(refname)".to_owned(),
        ];
        args.extend(prefixes.iter().cloned());
        let out = self.run(args).await?;
        let mut refs: Vec<_> = String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|line| {
                let (tip, name) = line.split_once(' ')?;
                Some(BundledRef {
                    name: name.to_owned(),
                    tip: GitOid::parse(tip).ok()?,
                })
            })
            .collect();
        refs.sort_by(|one, two| one.name.cmp(&two.name));
        Ok(refs)
    }

    /// Creates `name` at `oid`; refused if it exists, so nothing is ever
    /// overwritten.
    pub(super) async fn create_ref(&self, name: &str, oid: &GitOid) -> Result<(), HandoverError> {
        self.run(["update-ref", "--no-deref", name, oid.as_str(), ""])
            .await
            .map(|_| ())
    }

    /// Points `name`, one of Ensemblr's own refs, at `oid`.
    pub(super) async fn set_ref(&self, name: &str, oid: &GitOid) -> Result<(), HandoverError> {
        self.run(["update-ref", "--no-deref", name, oid.as_str()])
            .await
            .map(|_| ())
    }

    /// Fetches the commit `oid` from `remote`, which GitHub serves when
    /// it is reachable there: best effort, within [`FETCH_PATIENCE`].
    pub(super) async fn fetch_commit(&self, remote: &str, oid: &GitOid) {
        let command = self.command([
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--",
            remote,
            oid.as_str(),
        ]);
        let _fetched = tokio::time::timeout(FETCH_PATIENCE, Self::output(command, true)).await;
    }
}
