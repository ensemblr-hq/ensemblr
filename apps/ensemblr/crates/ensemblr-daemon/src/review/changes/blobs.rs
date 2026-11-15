//! The bytes behind a Workspace's pictures (ADR 0193): the file a
//! `ReadText` would read, resolved under its rules, and a git blob by its
//! content hash.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::review::ContentHash;
use ensemblr_protocol::{Failure, FileRef};

use super::{blocking, files};
use crate::git::read;
use crate::shared::Shared;
use crate::stats::side;

/// The real path of `file` as `ReadText` resolves it: a file of the
/// worktree, or one an agent cited anywhere.
///
/// # Errors
///
/// `review` `not_a_file` or `file_unreadable`.
pub(crate) async fn file_path(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    file: FileRef,
) -> Result<PathBuf, Failure> {
    blocking(shared, workspace, move |repo, _, _| {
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
        Ok(Some(read::blob(repo, id)?))
    })
    .await
}
