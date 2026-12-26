//! The Project's default branch, and the base refresh before a Workspace is
//! created: fetch, then pick where to fork, then fast-forward the local
//! copy by `update-ref` when no worktree has it checked out. Best effort:
//! anything that stops it is a notice, and creation goes on from what is
//! there, offline included (the guide's "Creating a workspace").

use std::path::Path;
use std::time::Duration;

use ensemblr_core::branch::WorktreeEntry;
use ensemblr_core::layers::DEFAULT_REMOTE;
use ensemblr_protocol::{Failure, GitCommand, Notice, RefreshSkip};

use crate::config::Config;
use crate::git::{cli, read};

/// How long a fetch may take before the remote counts as out of reach.
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// The branch a default branch falls back to, in order, when the remote
/// names none.
const DEFAULT_BRANCHES: [&str; 2] = ["main", "master"];

/// Where a cut forks, and what went differently.
#[derive(Debug, Default)]
pub(super) struct Refreshed {
    /// The commit to fork from, if the branch exists anywhere.
    pub(super) fork: Option<String>,
    /// Why the branch wasn't refreshed, or forked from the local copy.
    pub(super) notices: Vec<Notice>,
}

fn read_failed(error: &gix::Error) -> Failure {
    tracing::warn!(%error, "couldn't read the repository");
    Failure::GitFailed {
        command: GitCommand::Read,
        status: None,
    }
}

/// The commit `name` points at in the repository at `root`, if it exists.
fn commit(root: &Path, name: &str) -> Result<Option<gix::ObjectId>, Failure> {
    let repo = read::open(root).map_err(|error| read_failed(&error))?;
    Ok(read::resolve(&repo, name).ok())
}

/// The remote a base is found through and fetched from: `configured`, or
/// [`DEFAULT_REMOTE`] when the checkout at `root` has no such remote. A
/// committed `remote_origin` can name one that a fresh clone lacks, and
/// creating a Workspace mustn't differ by Machine.
///
/// # Errors
///
/// When git can't read the checkout's config.
pub(super) async fn remote(
    config: &Config,
    root: &Path,
    configured: String,
) -> Result<String, Failure> {
    Ok(match cli::remote_url(config, root, &configured).await? {
        Some(_) => configured,
        None => DEFAULT_REMOTE.to_owned(),
    })
}

/// The Project's default branch: the one `<remote>/HEAD` names, else `main`
/// or `master`, each looked for as a local branch and then as `remote`'s
/// tracking ref, the order the automation checkout uses (ADR 0250).
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `root` - the Project's clone.
/// * `remote` - the remote's name.
///
/// # Returns
///
/// The branch without `<remote>/`, or `None` when no candidate exists.
///
/// # Errors
///
/// A [`Failure`] when git or the repository can't be read.
pub(super) async fn default_branch(
    config: &Config,
    root: &Path,
    remote: &str,
) -> Result<Option<String>, Failure> {
    if let Some(head) = cli::remote_head(config, root, remote).await? {
        return Ok(Some(head));
    }
    for candidate in DEFAULT_BRANCHES {
        if commit(root, &format!("refs/heads/{candidate}"))?.is_some()
            || commit(root, &format!("refs/remotes/{remote}/{candidate}"))?.is_some()
        {
            return Ok(Some(candidate.to_owned()));
        }
    }
    Ok(None)
}

fn skipped(reason: RefreshSkip) -> Notice {
    Notice::BaseRefreshSkipped { reason }
}

/// Fetches `branch` from `remote`, then picks where to fork from it: the
/// remote-tracking ref when the local copy is behind or equal, which is
/// then fast-forwarded unless a worktree has it checked out; the local
/// copy when it is ahead or has diverged (ADR 0043 §9, decided for the
/// local copy).
pub(super) async fn refresh(
    config: &Config,
    root: &Path,
    remote: &str,
    branch: &str,
    worktrees: &[WorktreeEntry],
) -> Result<Refreshed, Failure> {
    let mut notices: Vec<Notice> = fetch(config, root, remote, branch)
        .await?
        .into_iter()
        .collect();
    let local = commit(root, &format!("refs/heads/{branch}"))?;
    let upstream = commit(root, &format!("refs/remotes/{remote}/{branch}"))?;
    let fork = match (local, upstream) {
        (None, upstream) => upstream,
        (Some(local), None) => {
            if notices.is_empty() {
                notices.push(skipped(RefreshSkip::NoUpstream));
            }
            Some(local)
        }
        (Some(local), Some(upstream)) => {
            let copies = Copies {
                branch,
                local,
                upstream,
            };
            Some(choose(config, root, &copies, worktrees, &mut notices).await?)
        }
    };
    Ok(Refreshed {
        fork: fork.map(|commit| commit.to_string()),
        notices,
    })
}

/// Fetches `branch`; why that didn't happen, if it didn't.
async fn fetch(
    config: &Config,
    root: &Path,
    remote: &str,
    branch: &str,
) -> Result<Option<Notice>, Failure> {
    if cli::remote_url(config, root, remote).await?.is_none() {
        return Ok(Some(skipped(RefreshSkip::NoUpstream)));
    }
    Ok(
        match cli::fetch(config, root, remote, branch, FETCH_TIMEOUT).await {
            Ok(()) => None,
            Err(cli::FetchFailed::TimedOut) => Some(skipped(RefreshSkip::Offline)),
            Err(cli::FetchFailed::Failed) => Some(skipped(RefreshSkip::FetchFailed)),
        },
    )
}

/// A branch's local copy and its remote-tracking ref.
struct Copies<'a> {
    branch: &'a str,
    local: gix::ObjectId,
    upstream: gix::ObjectId,
}

/// Where to fork when both copies exist: the local one when it is ahead,
/// else the upstream, fast-forwarding the local copy when it is behind.
async fn choose(
    config: &Config,
    root: &Path,
    copies: &Copies<'_>,
    worktrees: &[WorktreeEntry],
    notices: &mut Vec<Notice>,
) -> Result<gix::ObjectId, Failure> {
    // gix's Repository isn't Send, so it must not live across the await below.
    let (ahead, behind) = {
        let repo = read::open(root).map_err(|error| read_failed(&error))?;
        read::ahead_behind(&repo, copies.local, copies.upstream)
            .map_err(|error| read_failed(&error))?
    };
    if ahead > 0 {
        notices.push(if behind == 0 {
            Notice::ForkedFromLocalBase
        } else {
            skipped(RefreshSkip::Diverged)
        });
        return Ok(copies.local);
    }
    if behind > 0 {
        let held = worktrees
            .iter()
            .any(|worktree| worktree.branch.as_deref() == Some(copies.branch));
        if held {
            // The Workspace still forks from the fetched upstream; only the
            // local copy stays where its worktree has it, so there is
            // nothing to tell the user (a Project opened in place always
            // has its Base branch checked out).
            tracing::debug!(
                branch = copies.branch,
                "the base branch is checked out elsewhere; forking from its upstream"
            );
        } else {
            let (new, old) = (copies.upstream.to_string(), copies.local.to_string());
            let name = format!("refs/heads/{}", copies.branch);
            if let Err(failure) = cli::update_ref(config, root, &name, &new, Some(&old)).await {
                tracing::warn!(%failure, branch = copies.branch, "couldn't fast-forward the base branch");
            }
        }
    }
    Ok(copies.upstream)
}

/// Fetches `branch` from `remote` so that a branch only the remote has can
/// be tracked. Quietly: the base refresh reports the remote's state.
pub(super) async fn fetch_quietly(config: &Config, root: &Path, remote: &str, branch: &str) {
    if let Err(failed) = cli::fetch(config, root, remote, branch, FETCH_TIMEOUT).await {
        tracing::debug!(?failed, branch, "couldn't fetch the branch to adopt");
    }
}

/// Whether the commit-ish `name` exists in the repository at `root`.
pub(super) fn exists(root: &Path, name: &str) -> Result<bool, Failure> {
    commit(root, name).map(|found| found.is_some())
}

/// The commit `name` names in the repository at `root`.
pub(super) fn resolve(root: &Path, name: &str) -> Result<Option<String>, Failure> {
    commit(root, name).map(|found| found.map(|commit| commit.to_string()))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use super::default_branch;
    use crate::control::ops::workspace::tests::fixture::Fixture;

    /// Runs git with `args` in `dir` under a throwaway identity.
    fn git(dir: &Path, args: &[&str]) {
        let done = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.test"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(done.success(), "git {args:?}");
    }

    #[tokio::test]
    async fn a_remote_only_main_is_the_default_branch_ahead_of_a_local_master() {
        let fixture = Fixture::new().await;
        let clone = tempfile::tempdir().unwrap();
        git(
            clone.path(),
            &["init", "--quiet", "--initial-branch=master"],
        );
        git(
            clone.path(),
            &["commit", "--quiet", "--allow-empty", "-m", "one"],
        );
        git(
            clone.path(),
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        );

        let found = default_branch(&fixture.shared.config, clone.path(), "origin")
            .await
            .unwrap();

        assert_eq!(found.as_deref(), Some("main"));
    }
}
