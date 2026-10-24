//! The wizard's GitHub side (phase 15 §1.6, §2.5, Builder B): the owners a
//! repository can be created under (`gh api user`, then
//! `user/memberships/orgs`; an organization is Owners only when members
//! can't create repositories and the user isn't an admin, No access on a
//! 403), the repositories to open (`gh repo list`), and Quick start: `git
//! init`, one empty commit, then `gh repo create <owner>/<name> --private
//! --source . --push`, best effort. A failed publish leaves the local
//! Project with a notice. The owner used last is kept in the local table
//! under `gh.last_owner`.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// The owners → `GhOwners`.
///
/// # Errors
///
/// `gh_unavailable`, `gh_failed`.
#[expect(clippy::unused_async, reason = "phase 15 step 0: Builder B runs gh")]
pub(crate) async fn owners(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let _ = shared;
    Err(Failure::Unsupported)
}

/// `owner`'s repositories, or the user's → `GhRepositories`.
///
/// # Errors
///
/// `gh_unavailable`, `gh_failed`.
#[expect(clippy::unused_async, reason = "phase 15 step 0: Builder B runs gh")]
pub(crate) async fn repositories(
    shared: &Arc<Shared>,
    owner: Option<String>,
) -> Result<Response, Failure> {
    let _ = (shared, owner);
    Err(Failure::Unsupported)
}

/// A new Project named `name` in `parent`, or `<root>/repos/`, published
/// under `owner` where `gh` can → `ProjectCreated`.
///
/// # Errors
///
/// `invalid_name`, `destination_exists`, `git_failed`, `forbidden_place`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder B runs git and gh"
)]
pub(crate) async fn create(
    shared: &Arc<Shared>,
    name: String,
    parent: Option<PathBuf>,
    owner: Option<String>,
) -> Result<Response, Failure> {
    let _ = (shared, name, parent, owner);
    Err(Failure::Unsupported)
}
