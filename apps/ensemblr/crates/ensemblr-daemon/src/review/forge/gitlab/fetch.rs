//! The `glab api` calls the merge request's side runs.
//!
//! shortcut: every call answers `NotGithub` until phase 28 writes the
//! repository read, the merge request, its pipeline, its discussions, its
//! deployments, the merge, Mark ready and the retarget here; their
//! signatures are the ones `super::super::fetch` dispatches to.

#![expect(
    clippy::unused_async,
    reason = "the dispatch awaits every forge's call alike; phase 28's calls await `glab`"
)]

use std::path::Path;

use ensemblr_core::BranchName;
use ensemblr_core::forge::ForgeRepo;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{Check, ForgeThread, PrSnapshot};
use ensemblr_protocol::{Failure, ReviewFailure};

use crate::config::Config;
use crate::review::forge::store::Repo;
use crate::review::run::Ran;

/// What every call answers until phase 28.
fn not_yet() -> Failure {
    Failure::Review(ReviewFailure::NotGithub)
}

/// Reads the project's facts, as `forge` names it.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn repo_view(
    _config: &Config,
    _root: &Path,
    _forge: &ForgeRepo,
) -> Result<Repo, Failure> {
    Err(not_yet())
}

/// Reads the merge request of `branch`.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn pr_view(
    _config: &Config,
    _dir: &Path,
    _repo: &Repo,
    _branch: &BranchName,
) -> Result<Option<PrSnapshot>, Failure> {
    Err(not_yet())
}

/// Reads merge request `number`'s checks.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn pr_checks(
    _config: &Config,
    _dir: &Path,
    _repo: &Repo,
    _number: u64,
    _required: bool,
) -> Result<Vec<Check>, Failure> {
    Err(not_yet())
}

/// Reads merge request `number`'s discussions.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn threads(
    _config: &Config,
    _repo: &Repo,
    _number: u64,
) -> Result<Vec<ForgeThread>, Failure> {
    Err(not_yet())
}

/// Reads the deployment preview for `head`.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn deployment(
    _config: &Config,
    _repo: &Repo,
    _head: CommitId,
) -> Result<Option<String>, Failure> {
    Err(not_yet())
}

/// Merges the merge request.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn pr_merge(
    _config: &Config,
    _dir: &Path,
    _repo: &Repo,
    _pr: (u64, CommitId),
    _method: MergeMethod,
    _admin: bool,
) -> Result<Ran, Failure> {
    Err(not_yet())
}

/// Takes the merge request out of draft.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn pr_ready(
    _config: &Config,
    _dir: &Path,
    _repo: &Repo,
    _number: u64,
) -> Result<(), Failure> {
    Err(not_yet())
}

/// Retargets the merge request.
///
/// # Errors
///
/// [`ReviewFailure::NotGithub`] until phase 28.
pub(in crate::review) async fn pr_edit_base(
    _config: &Config,
    _dir: &Path,
    _repo: &Repo,
    _number: u64,
    _base: &str,
) -> Result<(), Failure> {
    Err(not_yet())
}
