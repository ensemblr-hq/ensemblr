//! Continue's git: where the successor starts, the fetched Base branch
//! with the commits after the merged head replayed on it or else `HEAD`,
//! and the one `git switch` that moves the worktree onto it.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::review::CommitId;
use ensemblr_core::{BranchName, RepoPath};
use ensemblr_protocol::{Failure, ForkedBecause, GitCommand, Notice};
use tokio::process::Command;

use crate::config::Config;
use crate::git::{WorkspaceGit, cli, read};

/// How long the fetch of the base may take.
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// Where the successor of `git`'s Workspace starts, its pull request
/// merged at `merged`; with the notice when that is its `HEAD`.
///
/// # Errors
///
/// [`Failure::GitFailed`] when the worktree's `HEAD` can't be read.
pub(super) async fn start(
    config: &Config,
    git: &WorkspaceGit,
    root: &Path,
    merged: CommitId,
) -> Result<(String, Option<Notice>), Failure> {
    let head = cli::rev_parse(config, &git.worktree, "HEAD")
        .await?
        .ok_or(Failure::GitFailed {
            command: GitCommand::Read,
            status: None,
        })?;
    let kept = |reason| Ok((head.clone(), Some(Notice::ForkedFromHead { reason })));
    let Some(tip) = fetched_base(config, git, root).await else {
        return kept(ForkedBecause::BaseUnresolved);
    };
    let (dir, merged) = (&git.worktree, merged.to_string());
    if is_ancestor(config, dir, &head, &merged).await {
        // Everything on HEAD merged: the base has it.
        return Ok((tip, None));
    }
    if !is_ancestor(config, dir, &merged, &head).await {
        return kept(ForkedBecause::Diverged);
    }
    match replay(config, dir, (&merged, &head), &tip).await {
        Some(start) => Ok((start, None)),
        None => kept(ForkedBecause::ReplayConflicted),
    }
}

/// The tip of `git`'s Base branch, fetched from its remote just now.
async fn fetched_base(config: &Config, git: &WorkspaceGit, root: &Path) -> Option<String> {
    let base = git.base.as_ref()?.bare(&git.remote).to_owned();
    // Only a remote the repository names, as the base refresh checks.
    if !matches!(
        cli::remote_url(config, root, &git.remote).await,
        Ok(Some(_))
    ) {
        return None;
    }
    if let Err(failed) = cli::fetch(config, root, &git.remote, &base, FETCH_TIMEOUT).await {
        tracing::warn!(?failed, %base, "couldn't fetch the base to continue on");
        return None;
    }
    let tracking = format!("refs/remotes/{}/{base}", git.remote);
    cli::rev_parse(config, root, &tracking).await.ok().flatten()
}

/// Whether `one` is `two` or in its history.
async fn is_ancestor(config: &Config, dir: &Path, one: &str, two: &str) -> bool {
    output(config, dir, &["merge-base", "--is-ancestor", one, two])
        .await
        .is_some()
}

/// `merged..head` replayed onto `onto` without touching the worktree, as
/// `git cherry-pick` would: each commit a three-way merge from its parent
/// (`git merge-tree --merge-base`, git 2.40 or later), committed with its
/// author and message. The last commit; `None` when one conflicts, is a
/// merge, or git fails.
async fn replay(
    config: &Config,
    dir: &Path,
    (merged, head): (&str, &str),
    onto: &str,
) -> Option<String> {
    let range = format!("{merged}..{head}");
    let listed = output(config, dir, &["rev-list", "--reverse", "--parents", &range]).await?;
    let mut onto = onto.to_owned();
    for line in listed.lines() {
        // A merge has two parents: never replayed.
        let [commit, parent] = line.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        onto = pick(config, dir, (commit, parent), &onto).await?;
    }
    Some(onto)
}

/// `commit`, a child of `parent`, picked onto `onto`.
async fn pick(
    config: &Config,
    dir: &Path,
    (commit, parent): (&str, &str),
    onto: &str,
) -> Option<String> {
    let base = format!("--merge-base={parent}");
    let merged = output(
        config,
        dir,
        &[
            "merge-tree",
            "--write-tree",
            "--no-messages",
            &base,
            onto,
            commit,
        ],
    )
    .await?;
    let tree = merged.lines().next()?.to_owned();
    let had = output(config, dir, &["rev-parse", &format!("{onto}^{{tree}}")]).await?;
    if had.trim() == tree {
        // `onto` has it already: nothing to commit.
        return Some(onto.to_owned());
    }
    let format = "--format=%an%x00%ae%x00%ad%x00%B";
    let what = [
        "show",
        "-s",
        "--no-show-signature",
        "--date=raw",
        format,
        commit,
    ];
    let what = output(config, dir, &what).await?;
    let mut fields = what.splitn(4, '\0');
    let (name, email, date, message) = (
        fields.next()?,
        fields.next()?,
        fields.next()?,
        fields.next()?,
    );
    let mut command = cli::git(config, dir, &[]);
    command
        .envs([
            ("GIT_AUTHOR_NAME", name),
            ("GIT_AUTHOR_EMAIL", email),
            ("GIT_AUTHOR_DATE", date),
        ])
        .args(["commit-tree", &tree, "-p", onto, "-m", message.trim_end()]);
    Some(run(command).await?.trim().to_owned())
}

/// `git args` in `dir`: what it printed, if it exited 0.
async fn output(config: &Config, dir: &Path, args: &[&str]) -> Option<String> {
    let mut command = cli::git(config, dir, &[]);
    command.args(args);
    run(command).await
}

/// What `command` printed, if it exited 0; `None`, logged, otherwise.
async fn run(mut command: Command) -> Option<String> {
    let ran = match command.output().await {
        Ok(ran) => ran,
        Err(error) => {
            tracing::warn!(%error, "couldn't start git");
            return None;
        }
    };
    if ran.status.success() {
        return Some(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    tracing::debug!(
        status = ?ran.status.code(),
        stderr = %String::from_utf8_lossy(&ran.stderr).trim(),
        "git said no while continuing"
    );
    None
}

/// Moves `worktree` onto a new `branch` at `start`, carrying its
/// uncommitted work over, tracking nothing.
///
/// # Errors
///
/// [`Failure::UncommittedWouldBeOverwritten`] naming the files git refused
/// to rewrite, which leaves everything as it was, and
/// [`Failure::GitFailed`] for anything else.
pub(super) async fn switch(
    config: &Config,
    worktree: &Path,
    branch: &BranchName,
    start: &str,
) -> Result<(), Failure> {
    let mut command = cli::git(config, worktree, &[]);
    command.args([
        "switch",
        "--quiet",
        "--no-track",
        "-c",
        branch.as_str(),
        start,
    ]);
    let ran = command.output().await.map_err(|error| {
        tracing::warn!(%error, "couldn't start git switch");
        Failure::GitFailed {
            command: GitCommand::Branch,
            status: None,
        }
    })?;
    if ran.status.success() {
        return Ok(());
    }
    let files = overwritten(worktree, start).await;
    if files.is_empty() {
        tracing::warn!(stderr = %String::from_utf8_lossy(&ran.stderr).trim(), "git switch failed");
        return Err(Failure::GitFailed {
            command: GitCommand::Branch,
            status: ran.status.code(),
        });
    }
    Err(Failure::UncommittedWouldBeOverwritten { files })
}

/// The files with uncommitted changes, untracked ones too, that differ
/// between `worktree`'s `HEAD` and `start`: what a switch would rewrite.
async fn overwritten(worktree: &Path, start: &str) -> Vec<RepoPath> {
    let (worktree, start) = (worktree.to_owned(), start.to_owned());
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&worktree).ok()?;
        let (head, _) = read::head(&repo).ok()?;
        let start = read::resolve(&repo, &start).ok()?;
        let changed: BTreeSet<String> = read::changed_between(&repo, head, start)
            .ok()?
            .into_iter()
            .collect();
        let dirty: BTreeSet<String> = read::status_paths(&repo).ok()?.into_iter().collect();
        Some(
            dirty
                .intersection(&changed)
                .filter_map(|path| RepoPath::parse(path).ok())
                .collect(),
        )
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_default()
}
