//! [`Client`]'s review requests that name a worktree (phase 21): the `_in`
//! twin of each, `None` meaning the root worktree. A child of `review`, so it
//! reaches the private `Client::review`.

use ensemblr_core::review::{ContentHash, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    CommitInfo, DirListing, FileDiff, ReviewRequest, ReviewResponse, ReviewUpdate, TextAnswer,
    TextRef,
};

use super::{ChangesFeed, Feed, FilesFeed};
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

    /// Follows the files of `worktree`, a Child worktree of `workspace`, or
    /// of its root worktree for `None`; hold it only while All files shows.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_files_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
    ) -> Result<FilesFeed, ClientError> {
        Feed::open(
            self,
            ReviewRequest::SubscribeFiles {
                workspace,
                worktree,
            },
            |response| matches!(response, ReviewResponse::FilesSubscribed).then_some(()),
            |update| matches!(update, ReviewUpdate::Files).then_some(()),
        )
        .await
    }

    /// A text read in `worktree`, a Child worktree of `workspace`, or in its
    /// root worktree for `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_text_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        text: TextRef,
    ) -> Result<Box<TextAnswer>, ClientError> {
        let request = ReviewRequest::ReadText {
            workspace,
            text,
            worktree,
        };
        match self.review(request).await? {
            ReviewResponse::Text { text } => Ok(text),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// A page of `dir` (`None`: the root folder) in `worktree`, a Child
    /// worktree of `workspace`, or in its root worktree for `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_directory_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        dir: Option<RepoPath>,
        offset: u32,
        limit: u32,
    ) -> Result<DirListing, ClientError> {
        let request = ReviewRequest::ListDirectory {
            workspace,
            dir,
            offset,
            limit,
            worktree,
        };
        match self.review(request).await? {
            ReviewResponse::Directory { listing } => Ok(listing),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Which of `paths`, at most 500, git leaves out of `worktree`, a Child
    /// worktree of `workspace`, or of its root worktree for `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn ignored_paths_in(
        &self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        paths: Vec<RepoPath>,
    ) -> Result<Vec<RepoPath>, ClientError> {
        let request = ReviewRequest::IgnoredPaths {
            workspace,
            paths,
            worktree,
        };
        match self.review(request).await? {
            ReviewResponse::Ignored { paths } => Ok(paths),
            _ => Err(ClientError::Unexpected),
        }
    }
}
