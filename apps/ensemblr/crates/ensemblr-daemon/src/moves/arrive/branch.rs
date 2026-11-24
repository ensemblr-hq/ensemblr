//! What `Apply` checks before it writes anything that could move a branch
//! (ADR 0194): the target never moves a branch it has commits on, since
//! `checkout -B` would reset it silently.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::Path;

use ensemblr_core::bundle::{BundleRecord, GitOid};
use ensemblr_core::{BaseBranch, BranchName, ProjectId, WorkspaceId, layers};
use ensemblr_protocol::MoveFailure;

use super::record;
use crate::git::cli;
use crate::settings;
use crate::shared::Shared;
use crate::workspace_bundle::{self, BundleError};

fn failed(reason: impl Into<String>) -> MoveFailure {
    MoveFailure::Failed {
        reason: reason.into(),
    }
}

/// Runs git in `dir`, answering whether it exited 0 and what it printed.
async fn git(shared: &Shared, dir: &Path, args: &[&OsStr]) -> Result<(bool, String), MoveFailure> {
    let output = cli::git(&shared.config, dir, &[])
        .args(args)
        .output()
        .await
        .map_err(|error| {
            tracing::warn!(%error, "couldn't run git for a Move");
            failed("couldn't run git")
        })?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    ))
}

fn os<'a>(args: &'a [&'a str]) -> Vec<&'a OsStr> {
    args.iter().map(OsStr::new).collect()
}

/// Checks `branch` in the clone at `root` before the bundle is applied:
/// refused when another worktree has it checked out, and when the clone has
/// it with commits the bundle's head doesn't hold. Adds objects only.
///
/// # Errors
///
/// `BranchCheckedOut`, `BranchDiverged`, `BaseMissing` when the bundle's
/// commits can't be had, `Failed` for git or the disk.
pub(super) async fn check(
    shared: &Shared,
    (root, project): (&Path, ProjectId),
    branch: &BranchName,
    (record, bundle): (&BundleRecord, &Path),
) -> Result<(), MoveFailure> {
    let worktrees = cli::worktree_list(&shared.config, root)
        .await
        .map_err(|failure| {
            tracing::warn!(?failure, "couldn't list worktrees for a Move");
            failed("couldn't list the clone's worktrees")
        })?;
    if let Some(held) = worktrees
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(branch.as_str()))
    {
        return Err(MoveFailure::BranchCheckedOut {
            branch: branch.clone(),
            at: held.path.clone(),
        });
    }
    let name = format!("refs/heads/{branch}");
    let local = cli::rev_parse(&shared.config, root, &name)
        .await
        .map_err(|_| failed("couldn't read the branch"))?;
    let Some(local) = local else {
        return Ok(());
    };
    objects(
        shared,
        (root, project),
        (branch, record.base.as_ref().map(|base| &base.branch)),
        (&record.prerequisites, bundle),
    )
    .await?;
    let head = record.head.as_str();
    let (known, _) = git(
        shared,
        root,
        &os(&["cat-file", "-e", &format!("{head}^{{commit}}")]),
    )
    .await?;
    if !known {
        return Err(failed("the bundle's head isn't in the clone"));
    }
    let (ancestor, _) = git(
        shared,
        root,
        &os(&["merge-base", "--is-ancestor", &local, head]),
    )
    .await?;
    if ancestor {
        Ok(())
    } else {
        Err(MoveFailure::BranchDiverged {
            branch: branch.clone(),
        })
    }
}

/// Takes the bundle's commits into the clone so the branch can be compared
/// to its head. When what the bundle builds on is missing, it is fetched
/// from the Project's remote first: the branch, then `base`, then each
/// commit by its id, so a branch that was never pushed still arrives. Adds
/// objects only; no ref moves.
///
/// # Errors
///
/// `BaseMissing` naming a commit the remote didn't give, `Failed` when the
/// bundle still doesn't apply with everything it needs here.
async fn objects(
    shared: &Shared,
    (root, project): (&Path, ProjectId),
    (branch, base): (&BranchName, Option<&BaseBranch>),
    (needed, bundle): (&[GitOid], &Path),
) -> Result<(), MoveFailure> {
    let unbundle = || async {
        git(
            shared,
            root,
            &[
                OsStr::new("bundle"),
                OsStr::new("unbundle"),
                bundle.as_os_str(),
            ],
        )
        .await
        .map(|(done, _)| done)
    };
    if unbundle().await? {
        return Ok(());
    }
    let remote = remote(shared, root, project);
    let mut branches = vec![branch.as_str()];
    branches.extend(base.map(|base| base.bare(&remote)));
    match workspace_bundle::fetch_needed(shared, root, (&remote, &branches), needed).await {
        Ok(()) => {}
        Err(BundleError::BaseMissing(commit)) => return Err(MoveFailure::BaseMissing { commit }),
        Err(error) => return Err(failed(error.to_string())),
    }
    if unbundle().await? {
        Ok(())
    } else {
        Err(failed("the bundle doesn't apply"))
    }
}

/// The remote the Project at `root` fetches from: `origin` unless its
/// settings name another.
pub(super) fn remote(shared: &Shared, root: &Path, project: ProjectId) -> String {
    settings::layer_data(shared, project, settings::read(root).settings).map_or_else(
        |_| layers::DEFAULT_REMOTE.to_owned(),
        |data| layers::remote(&data.layers()),
    )
}

/// The refs under `refs/ensemblr/` the clone at `root` holds.
///
/// # Errors
///
/// `Failed` when git can't be run.
pub(super) async fn ensemblr_refs(
    shared: &Shared,
    root: &Path,
) -> Result<HashSet<String>, MoveFailure> {
    let (done, printed) = git(
        shared,
        root,
        &os(&["for-each-ref", "--format=%(refname)", "refs/ensemblr/"]),
    )
    .await?;
    if !done {
        return Err(failed("couldn't list the clone's refs"));
    }
    Ok(printed.lines().map(str::to_owned).collect())
}

/// The record of the bundle at `bundle`, for a package whose `state.json`
/// carries none, as an older source's does: read from the bundle's header,
/// with `head` as the WIP commit's parent once its objects are in the clone
/// at `root`. `base` is the Workspace's Base branch, fetched when the clone
/// lacks what the bundle builds on.
///
/// # Errors
///
/// `BaseMissing` when what the bundle builds on can't be had, `Failed` for a
/// bundle that doesn't read or holds no WIP commit.
pub(super) async fn derive(
    shared: &Shared,
    (root, project): (&Path, ProjectId),
    (workspace, branch, base): (WorkspaceId, &BranchName, Option<&BaseBranch>),
    bundle: &Path,
) -> Result<BundleRecord, MoveFailure> {
    let path = bundle.to_owned();
    let header = tokio::task::spawn_blocking(move || record::read_header(&path))
        .await
        .map_err(|_| failed("the daemon is stopping"))??;
    let size = std::fs::metadata(bundle)
        .map_err(|_| failed("couldn't measure the bundle"))?
        .len();
    objects(
        shared,
        (root, project),
        (branch, base),
        (&header.prerequisites, bundle),
    )
    .await?;
    let wip = header
        .refs
        .iter()
        .find(|(name, _)| name.starts_with("refs/ensemblr/wip/"))
        .map(|(_, tip)| tip.to_string())
        .ok_or_else(|| failed("the bundle holds no WIP commit"))?;
    let (found, printed) = git(
        shared,
        root,
        &os(&["rev-parse", "--verify", "--quiet", &format!("{wip}^")]),
    )
    .await?;
    let head = found
        .then(|| GitOid::parse(printed.trim()).ok())
        .flatten()
        .ok_or_else(|| failed("the WIP commit has no parent in the clone"))?;
    record::from_header(header, (workspace, branch), head, size)
}
