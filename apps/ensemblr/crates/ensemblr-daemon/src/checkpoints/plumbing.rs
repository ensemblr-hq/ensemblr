//! The git plumbing checkpoints run, through `git::cli::git` and so
//! `spawn::command` (phase 11, Builder C; plan §1.4).
//!
//! - A Workspace's files become a tree through a temporary index copied
//!   from the worktree's own (its stat data means `add` hashes only what
//!   changed), next to it in the git directory, removed after: the
//!   user's index is never written. Untracked files go in, ignored ones
//!   and `.context/` don't.
//! - The commit is Ensemblr's own (`cli::IDENTITY`, under
//!   `Config::git_env`), unsigned (`--no-gpg-sign`, so pinentry can't
//!   hold a turn), on `HEAD` unless it is unborn.
//! - Refs are written through `update-ref` with `core.hooksPath=/dev/null`,
//!   so a user's `reference-transaction` hook never runs: created only if
//!   absent, and deleted in one `--stdin` batch.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::io::AsyncWriteExt as _;
use tokio::process::Command;

use crate::config::Config;
use crate::git::cli;

/// What keeps a ref write from running the user's hooks.
const NO_HOOKS: [&str; 2] = ["-c", "core.hooksPath=/dev/null"];

/// A git command failed; its log line says which and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GitFailed;

/// One checkpoint ref, as `for-each-ref` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    /// The ref.
    pub(crate) name: String,
    /// That commit's tree.
    pub(crate) tree: String,
    /// The commit's subject.
    pub(crate) subject: String,
}

/// A worktree, and its own git directory, where the temporary index goes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Repo<'a> {
    pub(crate) config: &'a Config,
    pub(crate) worktree: &'a Path,
    pub(crate) git_dir: &'a Path,
}

/// A temporary index, removed with its lock when dropped: also when a
/// capture's time runs out and its git is killed.
#[derive(Debug)]
struct TempIndex(PathBuf);

impl Drop for TempIndex {
    fn drop(&mut self) {
        let mut lock = self.0.clone().into_os_string();
        lock.push(".lock");
        for path in [self.0.as_os_str(), lock.as_os_str()] {
            if let Err(error) = std::fs::remove_file(path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!(%error, path = %Path::new(path).display(), "couldn't remove a checkpoint's index");
            }
        }
    }
}

impl Repo<'_> {
    fn git(&self) -> Command {
        cli::git(self.config, self.worktree, &cli::IDENTITY)
    }

    /// Runs `command`, feeding it `input`: its output, or [`GitFailed`]
    /// (logged unless `quiet`).
    async fn run(
        mut command: Command,
        input: Option<Vec<u8>>,
        quiet: bool,
    ) -> Result<Vec<u8>, GitFailed> {
        command
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| {
            tracing::warn!(%error, "couldn't start git for a checkpoint");
            GitFailed
        })?;
        let mut stdin = child.stdin.take();
        let feed = async move {
            if let (Some(stdin), Some(input)) = (stdin.as_mut(), input) {
                let _closed = stdin.write_all(&input).await;
            }
            drop(stdin);
        };
        let ((), output) = tokio::join!(feed, child.wait_with_output());
        let output = output.map_err(|error| {
            tracing::warn!(%error, "git for a checkpoint failed");
            GitFailed
        })?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        if !quiet {
            let program = command.as_std().get_args().collect::<Vec<_>>();
            tracing::warn!(
                args = ?program,
                status = ?output.status.code(),
                stderr = %String::from_utf8_lossy(&output.stderr).trim(),
                "git failed for a checkpoint"
            );
        }
        Err(GitFailed)
    }

    async fn out<I, S>(&self, args: I) -> Result<Vec<u8>, GitFailed>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = self.git();
        command.args(args);
        Self::run(command, None, false).await
    }

    async fn line<I, S>(&self, args: I) -> Result<String, GitFailed>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let out = self.out(args).await?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    /// The tree of the worktree's files as they are: tracked changes and
    /// untracked files, but no ignored file and nothing in `.context/`.
    /// Returns the tree's id.
    pub(crate) async fn state_tree(&self) -> Result<String, GitFailed> {
        self.state_tree_with(&[]).await
    }

    /// [`Repo::state_tree`] with `ignored`, git's bytes for paths of the
    /// worktree, in it too whether git ignores them or not. Returns the
    /// tree's id.
    pub(crate) async fn state_tree_with(&self, ignored: &[Vec<u8>]) -> Result<String, GitFailed> {
        let index = TempIndex(
            self.git_dir
                .join(format!("ensemblr-ckpt-{}.index", uuid::Uuid::now_v7())),
        );
        match std::fs::copy(self.git_dir.join("index"), &index.0) {
            // shortcut: without an index (none written yet) every file is
            // hashed, and a force-added ignored file is left out.
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, "couldn't copy the index for a checkpoint");
                return Err(GitFailed);
            }
        }
        let indexed = |args: &[&str]| {
            let mut command = self.git();
            command.env("GIT_INDEX_FILE", &index.0).args(args);
            command
        };
        if !ignored.is_empty() {
            let mut command = indexed(&[
                "add",
                "--force",
                "--pathspec-from-file=-",
                "--pathspec-file-nul",
            ]);
            command.env("GIT_LITERAL_PATHSPECS", "1");
            Self::run(command, Some(nul_terminated(ignored)), false).await?;
        }
        let mut tree = Vec::new();
        for step in cli::TREE_STEPS {
            tree = Self::run(indexed(step), None, false).await?;
        }
        Ok(String::from_utf8_lossy(&tree).trim().to_owned())
    }

    /// A commit of `tree` with `message`, on `HEAD` unless it is unborn.
    pub(crate) async fn commit(&self, tree: &str, message: &str) -> Result<String, GitFailed> {
        let commit_tree = |parent: bool| {
            let mut command = self.git();
            command.args(["commit-tree", "--no-gpg-sign"]);
            if parent {
                command.args(["-p", "HEAD"]);
            }
            command.args(["-m", message, tree]);
            command
        };
        let made = match Self::run(commit_tree(true), None, true).await {
            Ok(made) => made,
            Err(GitFailed) if self.head().await.is_none() => {
                Self::run(commit_tree(false), None, false).await?
            }
            Err(GitFailed) => Self::run(commit_tree(true), None, false).await?,
        };
        Ok(String::from_utf8_lossy(&made).trim().to_owned())
    }

    /// Creates `name` at `commit`; refused if it exists.
    pub(crate) async fn create_ref(&self, name: &str, commit: &str) -> Result<(), GitFailed> {
        let mut args = NO_HOOKS.to_vec();
        args.extend(["update-ref", "--no-deref", name, commit, ""]);
        self.out(args).await.map(|_| ())
    }

    /// Deletes `names` in one transaction.
    pub(crate) async fn delete_refs(&self, names: &[String]) -> Result<(), GitFailed> {
        if names.is_empty() {
            return Ok(());
        }
        let input = names
            .iter()
            .fold(String::new(), |input, name| input + "delete " + name + "\n");
        let mut command = self.git();
        command.args(NO_HOOKS).args(["update-ref", "--stdin"]);
        Self::run(command, Some(input.into_bytes()), false)
            .await
            .map(|_| ())
    }

    /// The refs under `prefix`, each with its commit's tree and subject.
    pub(crate) async fn refs(&self, prefix: &str) -> Result<Vec<Listed>, GitFailed> {
        let text = self
            .line([
                "for-each-ref",
                "--format=%(refname)%09%(tree)%09%(subject)",
                prefix,
            ])
            .await?;
        Ok(text
            .lines()
            .filter_map(|line| {
                let mut fields = line.splitn(3, '\t');
                Some(Listed {
                    name: fields.next()?.to_owned(),
                    tree: fields.next()?.to_owned(),
                    subject: fields.next().unwrap_or_default().to_owned(),
                })
            })
            .collect())
    }

    /// The commit `name` points at, if it exists.
    pub(crate) async fn resolve(&self, name: &str) -> Option<String> {
        let commit = format!("{name}^{{commit}}");
        let mut command = self.git();
        command.args([
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &commit,
        ]);
        let out = Self::run(command, None, true).await.ok()?;
        Some(String::from_utf8_lossy(&out).trim().to_owned()).filter(|id| !id.is_empty())
    }

    /// `HEAD`'s commit; `None` while it is unborn.
    pub(crate) async fn head(&self) -> Option<String> {
        self.resolve("HEAD").await
    }

    /// How many commits `HEAD` has that `commit` hasn't.
    pub(crate) async fn commits_since(&self, commit: &str) -> u32 {
        if self.head().await.is_none() {
            return 0;
        }
        let range = format!("{commit}..HEAD");
        self.line(["rev-list", "--count", &range])
            .await
            .ok()
            .and_then(|count| count.parse().ok())
            .unwrap_or(0)
    }

    /// Each path that differs from `from` to `to`, with its status letter
    /// (`A`, `D`, `M`, `T`), as git's raw bytes.
    pub(crate) async fn diff(&self, from: &str, to: &str) -> Result<Vec<(u8, Vec<u8>)>, GitFailed> {
        let out = self
            .out([
                "diff-tree",
                "-r",
                "--no-renames",
                "--name-status",
                "-z",
                from,
                to,
            ])
            .await?;
        let mut fields = out
            .split(|byte| *byte == 0)
            .filter(|field| !field.is_empty());
        let mut changes = Vec::new();
        while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
            changes.push((status.first().copied().unwrap_or(b'M'), path.to_vec()));
        }
        Ok(changes)
    }

    /// How many paths differ from each of `trees` to `to`, in one
    /// `diff-tree --stdin`.
    pub(crate) async fn counts(
        &self,
        trees: &[&str],
        to: &str,
    ) -> Result<HashMap<String, u32>, GitFailed> {
        let input = trees
            .iter()
            .fold(String::new(), |input, tree| input + tree + " " + to + "\n");
        let mut command = self.git();
        command.args([
            "diff-tree",
            "--stdin",
            "-r",
            "--no-renames",
            "--name-only",
            "-z",
        ]);
        let out = Self::run(command, Some(input.into_bytes()), false).await?;
        Ok(count_pairs(&out))
    }

    /// Writes `paths` back from `source` into the worktree only.
    pub(crate) async fn restore(&self, source: &str, paths: &[Vec<u8>]) -> Result<(), GitFailed> {
        if paths.is_empty() {
            return Ok(());
        }
        let source = format!("--source={source}");
        let mut command = self.git();
        // The paths are names, never patterns.
        command.env("GIT_LITERAL_PATHSPECS", "1").args([
            "restore",
            &source,
            "--worktree",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ]);
        Self::run(command, Some(nul_terminated(paths)), false)
            .await
            .map(|_| ())
    }

    /// `path`, git's bytes for a file of the worktree, as a path in it.
    pub(crate) fn path(&self, path: &[u8]) -> PathBuf {
        self.worktree.join(OsStr::from_bytes(path))
    }
}

/// `paths` as `--pathspec-file-nul` reads them. Returns the bytes.
fn nul_terminated(paths: &[Vec<u8>]) -> Vec<u8> {
    paths
        .iter()
        .flat_map(|path| path.iter().copied().chain([0]))
        .collect()
}

/// `diff-tree --stdin --name-only -z`'s output, read: each pair that
/// differs starts with its `<from> <to>` line, then its paths; a pair that
/// doesn't is left out. The count by `<from>`.
fn count_pairs(out: &[u8]) -> HashMap<String, u32> {
    let mut counts = HashMap::new();
    let mut current: Option<String> = None;
    for field in out.split(|byte| *byte == 0) {
        let path = match field.iter().rposition(|byte| *byte == b'\n') {
            Some(end) => {
                let (header, path) = field.split_at_checked(end).unwrap_or((field, &[]));
                let header = String::from_utf8_lossy(header);
                current = header.split(' ').next().map(str::to_owned);
                path.get(1..).unwrap_or_default()
            }
            None => field,
        };
        if let (Some(from), false) = (&current, path.is_empty()) {
            *counts.entry(from.clone()).or_insert(0) += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::count_pairs;

    #[test]
    fn each_pairs_paths_count_for_its_first_tree() {
        let out = b"aaa zzz\nsrc/a.rs\0b\0bbb zzz\nc\0";

        let counts = count_pairs(out);

        assert_eq!(counts.get("aaa"), Some(&2));
        assert_eq!(counts.get("bbb"), Some(&1));
        assert_eq!(counts.get("zzz"), None);
        assert!(count_pairs(b"").is_empty());
    }
}
