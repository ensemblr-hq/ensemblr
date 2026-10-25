//! The close-out's fast-forward of the local Base branch (Ensemblr 0.2 ADR
//! 0086): fetch the remote's branch, then let
//! `ensemblr_core::review::base_sync::plan` decide, then act through phase
//! 4's git CLI: `update-ref` with the old value when no worktree has it
//! checked out, `merge --ff-only` in the root clone when that has it, and
//! nothing otherwise.

use std::path::{Path, PathBuf};
use std::str::FromStr as _;
use std::time::Duration;

use ensemblr_core::review::CommitId;
use ensemblr_core::review::base_sync::{BaseFacts, BaseStep, CheckedOut, plan};
use ensemblr_core::review::merge::{BaseSyncPlan, LocalBaseSync};
use ensemblr_core::review::settings;
use ensemblr_protocol::ReviewGit;

use crate::config::Config;
use crate::git::{cli, read};
use crate::review::github::facts::Facts;
use crate::review::run;
use crate::shared::Shared;

/// How long the fetch of the base may take.
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// The commit `revision` names in `root`.
async fn commit(config: &Config, root: &Path, revision: &str) -> Option<CommitId> {
    cli::rev_parse(config, root, revision)
        .await
        .ok()
        .flatten()
        .and_then(|id| CommitId::from_str(&id).ok())
}

/// Whether `local` has commits `fetched` hasn't.
async fn has_own(root: &Path, local: CommitId, fetched: CommitId) -> bool {
    let root = root.to_owned();
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&root).ok()?;
        let one = gix::ObjectId::Sha1(*local.as_bytes());
        let two = gix::ObjectId::Sha1(*fetched.as_bytes());
        read::merge_base(&repo, one, two).ok().map(|base| base != Some(one))
    })
    .await
    .ok()
    .flatten()
    // Unknown counts as its own: never touched.
    .unwrap_or(true)
}

/// Where `branch` is checked out, of the worktrees of the repository at
/// `root`.
async fn checked_out(config: &Config, root: &Path, branch: &str) -> CheckedOut {
    let Ok(worktrees) = cli::worktree_list(config, root).await else {
        return CheckedOut::Unknown;
    };
    let root: PathBuf = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
    match worktrees
        .iter()
        .find(|worktree| worktree.branch.as_deref() == Some(branch))
    {
        None => CheckedOut::Nowhere,
        Some(worktree) if worktree.path == root => CheckedOut::RootClone,
        Some(_) => CheckedOut::OtherWorktree,
    }
}

/// What is known of the local Base branch, after fetching it with
/// `fetch`.
async fn facts_of(shared: &Shared, facts: &Facts, fetch: bool) -> (BaseFacts, Option<String>) {
    let config = &shared.config;
    let enabled = settings::update_base_after_merge(&facts.layers.layers());
    let mut known = BaseFacts {
        enabled,
        upstream: false,
        local: None,
        fetched: None,
        local_has_own: false,
        checked_out: CheckedOut::Unknown,
    };
    let Some(base) = facts.base_name().filter(|_| enabled) else {
        return (known, None);
    };
    let (root, remote) = (&facts.root, &facts.remote);
    let tracking = format!("refs/remotes/{remote}/{base}");
    known.upstream = commit(config, root, &tracking).await.is_some();
    if !known.upstream {
        return (known, Some(base));
    }
    let fetched = !fetch
        || cli::fetch(config, root, remote, &base, FETCH_TIMEOUT)
            .await
            .is_ok();
    known.fetched = if fetched {
        commit(config, root, &tracking).await
    } else {
        None
    };
    known.local = commit(config, root, &format!("refs/heads/{base}")).await;
    if let (Some(local), Some(fetched)) = (known.local, known.fetched) {
        known.local_has_own = local != fetched && has_own(root, local, fetched).await;
    }
    known.checked_out = checked_out(config, root, &base).await;
    (known, Some(base))
}

/// Fetches the Base branch and fast-forwards it if it may.
pub(super) async fn run(shared: &Shared, facts: &Facts) -> LocalBaseSync {
    let (known, base) = facts_of(shared, facts, true).await;
    let step = plan(&known);
    let config = &shared.config;
    match (step, base) {
        (BaseStep::UpdateRef { old, new }, Some(base)) => {
            let name = format!("refs/heads/{base}");
            let (old, new) = (old.to_string(), new.to_string());
            match cli::update_ref(config, &facts.root, &name, &new, Some(&old)).await {
                Ok(()) => LocalBaseSync::FastForwarded,
                Err(failure) => {
                    tracing::warn!(%failure, "couldn't move the local Base branch");
                    LocalBaseSync::Unavailable
                }
            }
        }
        (BaseStep::MergeFfOnlyInRoot { new }, Some(_)) => {
            let new = new.to_string();
            let args = ["merge", "--ff-only", "--quiet", &new];
            match run::git(config, &facts.root, args, ReviewGit::MergeFfOnly).await {
                Ok(ran) if ran.succeeded() => LocalBaseSync::FastForwarded,
                Ok(ran) => LocalBaseSync::Blocked {
                    detail: ran.first_error_line().map(str::to_owned),
                },
                Err(failure) => {
                    tracing::warn!(%failure, "couldn't fast-forward the root clone");
                    LocalBaseSync::Blocked { detail: None }
                }
            }
        }
        (step, _) => outcome(step),
    }
}

/// What a step that does nothing comes to.
const fn outcome(step: BaseStep) -> LocalBaseSync {
    match step {
        BaseStep::UpToDate => LocalBaseSync::UpToDate,
        BaseStep::Diverged => LocalBaseSync::Diverged,
        BaseStep::CheckedOutElsewhere => LocalBaseSync::CheckedOutElsewhere,
        BaseStep::Disabled => LocalBaseSync::Disabled,
        BaseStep::NoUpstream => LocalBaseSync::NoUpstream,
        BaseStep::Unavailable | BaseStep::UpdateRef { .. } | BaseStep::MergeFfOnlyInRoot { .. } => {
            LocalBaseSync::Unavailable
        }
    }
}

/// What the preview expects, without fetching: the merge hasn't moved the
/// remote yet, so a branch level with its remote will be fast-forwarded.
pub(super) async fn predict(shared: &Shared, facts: &Facts) -> BaseSyncPlan {
    let (known, _) = facts_of(shared, facts, false).await;
    if !known.enabled {
        return BaseSyncPlan::Disabled;
    }
    if !known.upstream {
        return BaseSyncPlan::NoUpstream;
    }
    if known.local.is_none() {
        return BaseSyncPlan::Unknown;
    }
    if known.local_has_own {
        return BaseSyncPlan::Diverged;
    }
    match known.checked_out {
        CheckedOut::OtherWorktree => BaseSyncPlan::CheckedOutElsewhere,
        CheckedOut::Unknown => BaseSyncPlan::Unknown,
        CheckedOut::Nowhere | CheckedOut::RootClone => BaseSyncPlan::FastForward,
    }
}
