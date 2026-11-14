//! The Workspace bundle: a Workspace's git state (a WIP commit through a
//! temporary index, the commits origin doesn't have, the checkpoint and
//! archive refs) written to a file and applied on another clone, with the
//! places each Harness keeps a transcript and `.context/`'s ignore file.
//! Phase 19's Move builds and restores a Workspace from it. Every git
//! command goes through `git::cli`, one at a time per Project's clone (its
//! git lock), off the async threads.
//!
//! - `bundle`: the git of a bundle, written and applied; `git` its plumbing.
//! - `files`: the safe file helpers the rest uses: private temporary files,
//!   placing a file inside a root, and refusing links.
//! - `transcripts`: where each Harness keeps a transcript here.
//! - `context`: `.context/` and its ignore file.

mod bundle;
mod context;
mod files;
mod git;
#[cfg(test)]
mod tests;
mod transcripts;

use std::io;
use std::path::{Path, PathBuf};

use crate::shared::Shared;

/// What the name of every temporary file a bundle makes starts with.
const PREFIX: &str = ".ensemblr-bundle.";

/// The directory in the data directory where bundles wait while they are
/// written or applied.
const STAGING: &str = "bundle-tmp";

/// Why a bundle couldn't be written or applied.
#[derive(Debug, thiserror::Error)]
pub(crate) enum BundleError {
    /// A commit the bundle needs is missing.
    #[error("commit {0} is missing")]
    BaseMissing(String),
    /// The branch is checked out in another worktree.
    #[error("the branch is checked out at {}", .0.display())]
    BranchCheckedOut(PathBuf),
    /// The bundle doesn't fit.
    #[error("{size} bytes; at most {limit} move")]
    TooLarge {
        /// Its size.
        size: u64,
        /// The most.
        limit: u64,
    },
    /// git, or the disk, failed; the log says why.
    #[error("{0}")]
    Failed(String),
}

/// Runs `work`, which reads or writes files, off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, BundleError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| BundleError::Failed("the daemon is stopping".to_owned()))
}

/// Logs `error` on `path` and answers [`BundleError::Failed`].
fn disk_failed(error: &io::Error, path: &Path) -> BundleError {
    tracing::warn!(%error, path = %path.display(), "a bundle couldn't use a file");
    BundleError::Failed(format!("couldn't use {}", path.display()))
}

/// The staging directory, made private, its stale leftovers swept.
fn staging(shared: &Shared) -> Result<PathBuf, BundleError> {
    let directory = shared.config.places.data_dir.join(STAGING);
    files::private_directory(&directory).map_err(|error| disk_failed(&error, &directory))?;
    let leftovers: Vec<PathBuf> = std::fs::read_dir(&directory)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    files::sweep(&leftovers);
    Ok(directory)
}
