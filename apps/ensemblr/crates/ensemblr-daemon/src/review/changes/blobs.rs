//! The bytes behind a Workspace's pictures (ADR 0193): the file a
//! `ReadText` would read, resolved under its rules, and a git blob by its
//! content hash.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::attachment::STORE_MAX;
use ensemblr_core::review::ContentHash;
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_protocol::{BlobFailure, Failure, FileRef};

use super::{blocking, blocking_at, files};
use crate::git::read;
use crate::shared::Shared;
use crate::stats::side;

/// The real path of `file` as `ReadText` resolves it in `worktree`, a Child
/// worktree of `workspace`, or in its root worktree for `None`: a file of
/// that worktree, or one an agent cited anywhere.
///
/// # Errors
///
/// `review` `not_a_file` or `file_unreadable`, and `worktree_not_found`
/// for a child that isn't live.
pub(crate) async fn file_path(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    file: FileRef,
) -> Result<PathBuf, Failure> {
    blocking_at(shared, workspace, worktree, move |repo, _, _| {
        files::resolve(repo, &file).map(|(_, real)| real)
    })
    .await
}

/// The content of the git object `hash` in `workspace`'s repository;
/// `None` when the repository has no such object.
///
/// # Errors
///
/// The refusals of a review read.
pub(crate) async fn git_blob(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    hash: ContentHash,
) -> Result<Option<Vec<u8>>, Failure> {
    blocking(shared, workspace, move |repo, _, _| {
        let id = side::object_id(hash);
        if !repo.has_object(id) {
            return Ok(None);
        }
        // The header alone: an object over the cap is never inflated or hashed.
        let size = repo
            .find_header(id)
            .map_err(|_| Failure::Blob(BlobFailure::NotFound))?
            .size();
        if size > STORE_MAX {
            return Err(Failure::Blob(BlobFailure::TooLarge).into());
        }
        Ok(Some(read::blob(repo, id)?))
    })
    .await
}
