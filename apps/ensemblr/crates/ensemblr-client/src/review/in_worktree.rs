//! [`Client`]'s review requests that name a worktree (phase 21): the `_in`
//! twin of each, `None` meaning the root worktree. A child of `review`, so it
//! reaches the private `Client::review`.

use ensemblr_core::review::{ContentHash, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_protocol::{CommitInfo, FileDiff, ReviewRequest, ReviewResponse, ReviewUpdate};

use super::{ChangesFeed, Feed};
use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// Follows the change list of `worktree`, a Child worktree of
    /// `workspace`, or of its root worktree for `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_changes_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        source: DiffSource,
    ) -> Result<ChangesFeed, ClientError> {
        Feed::open(
            self,
            ReviewRequest::SubscribeChanges {
                workspace,
                source,
                worktree,
            },
            |response| match response {
                ReviewResponse::ChangesSubscribed { list } => Some(list),
                _ => None,
            },
            |update| match update {
                ReviewUpdate::Changes { list } => Some(list),
                _ => None,
            },
        )
        .await
    }

    /// The commits of `worktree`, a Child worktree of `workspace`, or of
    /// its root worktree for `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_commits_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        limit: u32,
    ) -> Result<Vec<CommitInfo>, ClientError> {
        match self
            .review(ReviewRequest::ListCommits {
                workspace,
                limit,
                worktree,
            })
            .await?
        {
            ReviewResponse::Commits { commits } => Ok(commits),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// One file's diff in `worktree`, a Child worktree of `workspace`, or
    /// in its root worktree for `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_file_diff_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        source: DiffSource,
        path: RepoPath,
        have: Vec<ContentHash>,
    ) -> Result<Box<FileDiff>, ClientError> {
        let request = ReviewRequest::ReadFileDiff {
            workspace,
            source,
            path,
            have,
            worktree,
        };
        match self.review(request).await? {
            ReviewResponse::FileDiff { diff } => Ok(diff),
            _ => Err(ClientError::Unexpected),
        }
    }
}
