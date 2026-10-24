//! The root directory (phase 15 §1.7, Builder A): kept in the local table
//! under `root`, judged by `ensemblr_core::root::verdict` over what is on
//! disk, and changed only after the user confirms. Changing it re-resolves
//! the places, makes the managed folders, points new clones, Workspaces and
//! the watcher there, and rechecks every Workspace for `Missing`; it moves
//! nothing and deletes nothing (ADR 0106; Ensemblr 0.2 ADR 0017).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// Whether `path` can be the root → `RootVerdict`.
///
/// # Errors
///
/// None yet; reading the folder never fails a verdict, it refuses.
pub(crate) fn check(shared: &Arc<Shared>, path: &Path) -> Result<Response, Failure> {
    let _ = (shared, path);
    Err(Failure::Unsupported)
}

/// Makes `path` the root → `RootChanged`, with a notice for clones under
/// its `repos/` no Project names.
///
/// # Errors
///
/// `root_refused` with the verdict's problem, `root_from_environment`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A reads the folder off the runtime's workers"
)]
pub(crate) async fn set(shared: &Arc<Shared>, path: PathBuf) -> Result<Response, Failure> {
    let _ = (shared, path);
    Err(Failure::Unsupported)
}
