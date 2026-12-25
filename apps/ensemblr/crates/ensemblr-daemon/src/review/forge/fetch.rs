//! The monitor's reads and writes on a forge, dispatched by `match` to the
//! forge's own module (ADR 0239): [`super::github::fetch`] for `gh`,
//! [`super::gitlab::fetch`] for `glab`.

use std::path::Path;

use ensemblr_core::BranchName;
use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{Check, ForgeThread, PrSnapshot};
use ensemblr_protocol::Failure;
use gix::ObjectId;

use super::store::Repo;
use super::{github, gitlab};
use crate::config::Config;
use crate::git::read;
use crate::review::run::Ran;

pub(in crate::review) use github::fetch::failure;

/// Whether finished request `head` belongs to Owned `branch` in checkout `dir`.
/// Missing commits or an unreadable branch cannot establish that history.
pub(super) async fn in_history(dir: &Path, branch: &BranchName, head: CommitId) -> bool {
    let dir = dir.to_owned();
    let branch = format!("refs/heads/{branch}");
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&dir).ok()?;
        let ours = read::resolve(&repo, &branch).ok()?;
        read::holds(&repo, ours, ObjectId::Sha1(*head.as_bytes()))
    })
    .await
    .ok()
    .flatten()
        == Some(true)
}

/// Reads `forge`'s repository facts: its merge methods, and on GitLab its
/// project id, merge policy and capabilities.
///
/// # Errors
///
/// The forge CLI's failure, or [`ensemblr_protocol::ReviewFailure::NotGithub`]
/// where the repository isn't one it can read.
pub(in crate::review) async fn repo_view(
    config: &Config,
    root: &Path,
    forge: &ForgeRepo,
) -> Result<Repo, Failure> {
    match forge.forge {
        Forge::Github => github::fetch::repo_view(config, root, forge).await,
        Forge::Gitlab => gitlab::fetch::repo_view(config, root, forge).await,
    }
}

/// Reads the pull request of `branch` in `repo`, if it has one.
///
/// # Errors
///
/// The forge CLI's failure.
pub(in crate::review) async fn pr_view(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    branch: &BranchName,
) -> Result<Option<PrSnapshot>, Failure> {
    match repo.forge.forge {
        Forge::Github => github::fetch::pr_view(config, dir, repo, branch).await,
        Forge::Gitlab => gitlab::fetch::pr_view(config, dir, repo, branch).await,
    }
}

/// Reads pull request `number`'s checks; with `required`, only those
/// branch protection requires. `head` pins GitLab reads to the snapshot commit.
///
/// # Errors
///
/// The forge CLI's failure.
pub(in crate::review) async fn pr_checks(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    number: u64,
    required: bool,
    head: CommitId,
) -> Result<Vec<Check>, Failure> {
    match repo.forge.forge {
        Forge::Github => github::fetch::pr_checks(config, dir, repo, number, required).await,
        Forge::Gitlab => gitlab::fetch::pr_checks(config, dir, repo, number, required, head).await,
    }
}

/// Reads `snapshot`'s review threads in `repo` using `config`.
///
/// # Errors
///
/// The forge CLI's failure.
pub(in crate::review) async fn threads(
    config: &Config,
    repo: &Repo,
    snapshot: &PrSnapshot,
) -> Result<Vec<ForgeThread>, Failure> {
    match repo.forge.forge {
        Forge::Github => github::fetch::threads(config, repo, snapshot.pr.number).await,
        Forge::Gitlab => gitlab::fetch::threads(config, repo, snapshot).await,
    }
}

/// Reads the deployment preview's link for `head`, if one exists.
///
/// # Errors
///
/// The forge CLI's failure.
pub(in crate::review) async fn deployment(
    config: &Config,
    repo: &Repo,
    head: CommitId,
) -> Result<Option<String>, Failure> {
    match repo.forge.forge {
        Forge::Github => github::fetch::deployment(config, repo, head).await,
        Forge::Gitlab => gitlab::fetch::deployment(config, repo, head).await,
    }
}

/// Merges pull request `(number, head)` with `method`, `admin` past
/// branch protection; the forge's own answer, for the caller to read.
///
/// # Errors
///
/// The forge CLI's failure to start.
pub(in crate::review) async fn pr_merge(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    pr: (u64, CommitId),
    method: MergeMethod,
    admin: bool,
) -> Result<Ran, Failure> {
    match repo.forge.forge {
        Forge::Github => github::fetch::pr_merge(config, dir, repo, pr, method, admin).await,
        Forge::Gitlab => gitlab::fetch::pr_merge(config, dir, repo, pr, method, admin).await,
    }
}

/// Takes pull request `number` out of draft.
///
/// # Errors
///
/// The forge CLI's failure.
pub(in crate::review) async fn pr_ready(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    number: u64,
) -> Result<(), Failure> {
    match repo.forge.forge {
        Forge::Github => github::fetch::pr_ready(config, dir, repo, number).await,
        Forge::Gitlab => gitlab::fetch::pr_ready(config, dir, repo, number).await,
    }
}

/// Retargets pull request `number` at `base`.
///
/// # Errors
///
/// The forge CLI's failure.
pub(in crate::review) async fn pr_edit_base(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    number: u64,
    base: &str,
) -> Result<(), Failure> {
    match repo.forge.forge {
        Forge::Github => github::fetch::pr_edit_base(config, dir, repo, number, base).await,
        Forge::Gitlab => gitlab::fetch::pr_edit_base(config, dir, repo, number, base).await,
    }
}

/// Whether finished request `head` belongs to Owned `branch` in checkout `dir`.
/// Missing commits or an unreadable branch cannot establish that history.
pub(super) async fn in_history(dir: &Path, branch: &BranchName, head: CommitId) -> bool {
    let dir = dir.to_owned();
    let branch = format!("refs/heads/{branch}");
    tokio::task::spawn_blocking(move || {
        let Ok(theirs) = gix::ObjectId::from_hex(head.to_string().as_bytes()) else {
            return false;
        };
        let Ok(repo) = read::open(&dir) else {
            return false;
        };
        let Ok(ours) = read::resolve(&repo, &branch) else {
            return false;
        };
        matches!(read::merge_base(&repo, theirs, ours), Ok(Some(base)) if base == theirs)
    })
    .await
    .unwrap_or(false)
}
