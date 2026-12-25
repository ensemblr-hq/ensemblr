//! Placement of a Workspace's branch and its request head.

use super::request_head;
use crate::settings::LayerData;
use crate::shared::Shared;
use crate::workspaces::{self, base};
use ensemblr_core::branch::{self, BranchFacts, BranchPlan, Placement, WorktreeEntry};
use ensemblr_core::forge::Forge;
use ensemblr_core::{BaseBranch, BranchName, Source, naming};
use ensemblr_protocol::{Failure, Notice};
use std::path::Path;

/// What placing a new Workspace's branch depends on.
pub(super) struct Placing<'a> {
    /// The forge the Project is on.
    pub(super) forge: Option<Forge>,
    /// The Project's checkout.
    pub(super) root: &'a Path,
    /// The remote.
    pub(super) remote: &'a str,
    /// Every worktree of the repository.
    pub(super) worktrees: &'a [WorktreeEntry],
    /// The layers, for the branch prefix.
    pub(super) layers: &'a LayerData,
    /// The Base branch, which an adopted Workspace refreshes.
    pub(super) base: Option<&'a BaseBranch>,
    /// What a cut forks from unless its source names a branch.
    pub(super) fork_source: Option<&'a str>,
    /// The new Workspace's folder name, which a cut branch is named after.
    pub(super) slug: &'a str,
}

/// The new Workspace's branch, and how `git worktree add` places it: an
/// adopted branch as git has it, after refreshing the base; a cut one
/// named after the folder, forked at another repository's pull request head
/// when `source` carries one, else as [`fork_point`] says.
///
/// # Errors
///
/// A [`Failure`] when there is no base to cut from, a fetch or a read of git
/// fails, or the branch name isn't valid.
pub(super) async fn place(
    shared: &Shared,
    plan: &BranchPlan,
    source: &Source,
    placing: &Placing<'_>,
    notices: &mut Vec<Notice>,
) -> Result<(BranchName, Placement), Failure> {
    let config = &shared.config;
    match (plan, source) {
        (BranchPlan::Adopt { branch }, _) => {
            refresh_base(config, placing, notices).await?;
            let facts = facts(config, placing, branch).await?;
            Ok((branch.clone(), branch::placement(plan, &facts, "")?))
        }
        (
            BranchPlan::Cut { .. },
            Source::PullRequest {
                number,
                from: Some(head),
                ..
            },
        ) => {
            refresh_base(config, placing, notices).await?;
            let request = (placing.forge.ok_or(Failure::Internal)?, *number);
            let commit = request_head::fetch(config, placing.root, request, head).await?;
            let branch = new_branch(shared, placing).await?;
            let placement = branch::placement(plan, &BranchFacts::default(), &commit)?;
            Ok((branch, placement))
        }
        (BranchPlan::Cut { fork_from }, _) => {
            let from = fork_from
                .as_deref()
                .or(placing.fork_source)
                .ok_or(Failure::BaseBranchMissing)?;
            let duplicate = matches!(
                source,
                Source::Branch {
                    duplicate: true,
                    ..
                }
            );
            let fork = fork_point(config, placing, from, duplicate, notices).await?;
            let branch = new_branch(shared, placing).await?;
            Ok((
                branch,
                branch::placement(plan, &BranchFacts::default(), &fork)?,
            ))
        }
    }
}

/// Refreshes the Base branch of `placing`, when it has one, adding what was
/// skipped to `notices`.
///
/// # Errors
///
/// As [`base::refresh`].
async fn refresh_base(
    config: &crate::config::Config,
    placing: &Placing<'_>,
    notices: &mut Vec<Notice>,
) -> Result<(), Failure> {
    let Some(base) = placing.base else {
        return Ok(());
    };
    let name = base.bare(placing.remote).to_owned();
    let refreshed = base::refresh(
        config,
        placing.root,
        placing.remote,
        &name,
        placing.worktrees,
    )
    .await?;
    notices.extend(refreshed.notices);
    Ok(())
}

/// The name a cut branch of `placing` gets, the user's prefix and the folder.
///
/// # Errors
///
/// `InvalidBranchName`.
async fn new_branch(shared: &Shared, placing: &Placing<'_>) -> Result<BranchName, Failure> {
    let name = naming::with_prefix(
        &workspaces::prefix(shared, placing.layers).await,
        placing.slug,
    );
    BranchName::new(name.clone()).map_err(|_| Failure::InvalidBranchName { branch: name })
}

/// What git knows of an adopted `branch`, fetched first when only the
/// remote may have it.
async fn facts(
    config: &crate::config::Config,
    placing: &Placing<'_>,
    branch: &BranchName,
) -> Result<BranchFacts, Failure> {
    let (root, remote) = (placing.root, placing.remote);
    let local = base::exists(root, &format!("refs/heads/{branch}"))?;
    if !local {
        base::fetch_quietly(config, root, remote, branch.as_str()).await;
    }
    let tracking = base::exists(root, &format!("refs/remotes/{remote}/{branch}"))?;
    Ok(BranchFacts {
        local,
        remote_ref: tracking.then(|| format!("{remote}/{branch}")),
    })
}

/// Where a cut forks from `branch`: a duplicated branch's own tip;
/// otherwise the branch refreshed first.
async fn fork_point(
    config: &crate::config::Config,
    placing: &Placing<'_>,
    branch: &str,
    duplicate: bool,
    notices: &mut Vec<Notice>,
) -> Result<String, Failure> {
    let (root, remote) = (placing.root, placing.remote);
    let name = BranchName::new(branch).map_err(|_| Failure::InvalidBranchName {
        branch: branch.to_owned(),
    })?;
    let missing = || Failure::BranchNotFound {
        branch: name.clone(),
    };
    if duplicate {
        let tip = match base::resolve(root, &format!("refs/heads/{branch}"))? {
            Some(tip) => Some(tip),
            None => base::resolve(root, &format!("refs/remotes/{remote}/{branch}"))?,
        };
        return tip.ok_or_else(missing);
    }
    let refreshed = base::refresh(config, root, remote, branch, placing.worktrees).await?;
    notices.extend(refreshed.notices);
    refreshed.fork.ok_or_else(missing)
}
