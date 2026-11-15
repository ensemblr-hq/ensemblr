//! What `Apply` checks before it writes anything that could move a branch
//! (ADR 0194): the target never moves a branch it has commits on, since
//! `checkout -B` would reset it silently.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::bundle::{BundleRecord, GitOid};
use ensemblr_core::{BranchName, ProjectId, WorkspaceId, layers};
use ensemblr_protocol::MoveFailure;

use super::record;
use crate::git::cli;
use crate::settings;
use crate::shared::Shared;

/// How long fetching the branch from origin may take.
const FETCH_PATIENCE: Duration = Duration::from_secs(30);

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

/// Whether the clone at `root` has a local branch `branch`.
///
/// # Errors
///
/// `Failed` when git can't be asked.
pub(super) async fn exists(
    shared: &Shared,
    root: &Path,
    branch: &BranchName,
) -> Result<bool, MoveFailure> {
    cli::rev_parse(&shared.config, root, &format!("refs/heads/{branch}"))
        .await
        .map(|found| found.is_some())
        .map_err(|_| failed("couldn't read the branch"))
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
        branch,
        (record.prerequisites.first(), bundle),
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
/// to its head, fetching the branch from origin once when what the bundle
/// builds on is missing. Adds objects only; no ref moves.
async fn objects(
    shared: &Shared,
    (root, project): (&Path, ProjectId),
    branch: &BranchName,
    (needed, bundle): (Option<&GitOid>, &Path),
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
    let remote = settings::layer_data(shared, project, settings::read(root).settings).map_or_else(
        |_| "origin".to_owned(),
        |data| layers::remote(&data.layers()),
    );
    if let Err(failed) = cli::fetch(
        &shared.config,
        root,
        &remote,
        branch.as_str(),
        FETCH_PATIENCE,
    )
    .await
    {
        tracing::debug!(?failed, "couldn't fetch the branch before a Move's check");
    }
    if unbundle().await? {
        return Ok(());
    }
    Err(MoveFailure::BaseMissing {
        commit: needed.map(ToString::to_string).unwrap_or_default(),
    })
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
/// carries none: read from the bundle's header, with `head` as the WIP
/// commit's parent once its objects are in the clone at `root`.
///
/// # Errors
///
/// `BaseMissing` when what the bundle builds on can't be had, `Failed` for a
/// bundle that doesn't read or holds no WIP commit.
pub(super) async fn derive(
    shared: &Shared,
    (root, project): (&Path, ProjectId),
    (workspace, branch): (WorkspaceId, &BranchName),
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
        branch,
        (header.prerequisites.first(), bundle),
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
