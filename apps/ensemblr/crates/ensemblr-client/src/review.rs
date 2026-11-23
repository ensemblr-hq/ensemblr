//! [`Client`]'s review, diff and pull request requests (phase 10): one
//! method per `ReviewRequest`, and the four subscriptions as [`Feed`]s.

mod feed;

use std::ops::Range;

use ensemblr_core::followup::Disposition;
use ensemblr_core::review::comment::Document;
use ensemblr_core::review::merge::{MergeMethod, MergeOutcome, MergePreview};
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_core::review::{CommentId, CommitId, ContentHash, DiffSource, ReplyId, TodoId};
use ensemblr_core::{RepoPath, SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    CommitInfo, ConflictDiff, ConflictList, DiffKey, DirListing, DiscardPreview, DiscardScope,
    DiscardToken, DocumentSelection, FileDiff, HunkWords, NewComment, Request, Response,
    ReviewRequest, ReviewResponse, ReviewUpdate, TextAnswer, TextRef,
};

pub use feed::{ChangesFeed, ChecksFeed, Feed, FeedEvent, FilesFeed, ReviewFeed};

use crate::client::Client;
use crate::error::ClientError;

/// What a discard did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Discarded {
    /// Tracked files reverted to `HEAD`.
    pub tracked: u32,
    /// Untracked files deleted.
    pub untracked: u32,
}

/// What a resolve or reopen did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The comments that changed.
    pub changed: Vec<CommentId>,
    /// The ones that couldn't.
    pub not_found: Vec<CommentId>,
}

/// Documents for a chat's Attachments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Documents {
    /// The documents.
    pub documents: Vec<Document>,
    /// How many there were, when more than the cap.
    pub capped: Option<u32>,
}

/// Where a review action's prompt went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionSent {
    /// The Session: the one asked for, or a new one.
    pub session: SessionId,
    /// What it did with the prompt.
    pub disposition: Disposition,
}

impl Client {
    /// Follows `workspace`'s change list for `source`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_changes(
        &self,
        workspace: WorkspaceId,
        source: DiffSource,
    ) -> Result<ChangesFeed, ClientError> {
        self.subscribe_changes_in(workspace, None, source).await
    }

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

    /// Follows `workspace`'s files and folders appearing, going and being
    /// renamed; hold it only while All files shows.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_files(&self, workspace: WorkspaceId) -> Result<FilesFeed, ClientError> {
        Feed::open(
            self,
            ReviewRequest::SubscribeFiles { workspace },
            |response| matches!(response, ReviewResponse::FilesSubscribed).then_some(()),
            |update| matches!(update, ReviewUpdate::Files).then_some(()),
        )
        .await
    }

    /// Follows `workspace`'s comments and todos.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_review(
        &self,
        workspace: WorkspaceId,
    ) -> Result<ReviewFeed, ClientError> {
        Feed::open(
            self,
            ReviewRequest::SubscribeReview { workspace },
            |response| match response {
                ReviewResponse::ReviewSubscribed { view } => Some(view),
                _ => None,
            },
            |update| match update {
                ReviewUpdate::Review { view } => Some(view),
                _ => None,
            },
        )
        .await
    }

    /// Follows `workspace`'s Checks tab; hold it only while the tab shows.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_checks(
        &self,
        workspace: WorkspaceId,
    ) -> Result<ChecksFeed, ClientError> {
        Feed::open(
            self,
            ReviewRequest::SubscribeChecks { workspace },
            |response| match response {
                ReviewResponse::ChecksSubscribed { checks } => Some(checks),
                _ => None,
            },
            |update| match update {
                ReviewUpdate::Checks { checks } => Some(checks),
                _ => None,
            },
        )
        .await
    }

    /// The branch's commits since the merge base, newest first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_commits(
        &self,
        workspace: WorkspaceId,
        limit: u32,
    ) -> Result<Vec<CommitInfo>, ClientError> {
        self.list_commits_in(workspace, None, limit).await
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

    /// One file's diff, with the texts not in `have`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_file_diff(
        &self,
        workspace: WorkspaceId,
        source: DiffSource,
        path: RepoPath,
        have: Vec<ContentHash>,
    ) -> Result<Box<FileDiff>, ClientError> {
        self.read_file_diff_in(workspace, None, source, path, have)
            .await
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

    /// The word diffs of hunks `hunks` of the diff `key`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_words(
        &self,
        workspace: WorkspaceId,
        key: DiffKey,
        hunks: Range<u32>,
    ) -> Result<Vec<HunkWords>, ClientError> {
        let request = ReviewRequest::ReadWords {
            workspace,
            key,
            hunks,
        };
        match self.review(request).await? {
            ReviewResponse::Words { words } => Ok(words),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// A text: a diff's side, or a file.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_text(
        &self,
        workspace: WorkspaceId,
        text: TextRef,
    ) -> Result<Box<TextAnswer>, ClientError> {
        match self
            .review(ReviewRequest::ReadText { workspace, text })
            .await?
        {
            ReviewResponse::Text { text } => Ok(text),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Marks `path` viewed as it is now, or takes the mark off.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_viewed(
        &self,
        workspace: WorkspaceId,
        path: RepoPath,
        viewed: bool,
    ) -> Result<(), ClientError> {
        self.review_done(ReviewRequest::SetViewed {
            workspace,
            path,
            viewed,
        })
        .await
    }

    /// What discarding `scope` would do.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn preview_discard(
        &self,
        workspace: WorkspaceId,
        scope: DiscardScope,
    ) -> Result<DiscardPreview, ClientError> {
        match self
            .review(ReviewRequest::PreviewDiscard { workspace, scope })
            .await?
        {
            ReviewResponse::DiscardPreview { preview } => Ok(preview),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Discards `scope`, unless it changed since the preview that gave
    /// `token`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`]: `discard_stale` when it changed.
    pub async fn discard(
        &self,
        workspace: WorkspaceId,
        scope: DiscardScope,
        token: DiscardToken,
    ) -> Result<Discarded, ClientError> {
        let request = ReviewRequest::Discard {
            workspace,
            scope,
            token,
        };
        match self.review(request).await? {
            ReviewResponse::Discarded { tracked, untracked } => {
                Ok(Discarded { tracked, untracked })
            }
            _ => Err(ClientError::Unexpected),
        }
    }

    /// A page of `dir` (`None`: the root), ignored entries included.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_directory(
        &self,
        workspace: WorkspaceId,
        dir: Option<RepoPath>,
        offset: u32,
        limit: u32,
    ) -> Result<DirListing, ClientError> {
        let request = ReviewRequest::ListDirectory {
            workspace,
            dir,
            offset,
            limit,
        };
        match self.review(request).await? {
            ReviewResponse::Directory { listing } => Ok(listing),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Which of `paths`, at most 500, git leaves out of the worktree:
    /// ignored, or under an ignored directory, and not tracked.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn ignored_paths(
        &self,
        workspace: WorkspaceId,
        paths: Vec<RepoPath>,
    ) -> Result<Vec<RepoPath>, ClientError> {
        let request = ReviewRequest::IgnoredPaths { workspace, paths };
        match self.review(request).await? {
            ReviewResponse::Ignored { paths } => Ok(paths),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The Workspace's conflicts.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_conflicts(
        &self,
        workspace: WorkspaceId,
    ) -> Result<ConflictList, ClientError> {
        match self
            .review(ReviewRequest::ListConflicts { workspace })
            .await?
        {
            ReviewResponse::Conflicts { conflicts } => Ok(conflicts),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// One conflicted file, ours against theirs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_conflict(
        &self,
        workspace: WorkspaceId,
        path: RepoPath,
        have: Vec<ContentHash>,
    ) -> Result<Box<ConflictDiff>, ClientError> {
        let request = ReviewRequest::ReadConflict {
            workspace,
            path,
            have,
        };
        match self.review(request).await? {
            ReviewResponse::Conflict { conflict } => Ok(conflict),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Writes comments, as the user.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn add_comments(
        &self,
        workspace: WorkspaceId,
        comments: Vec<NewComment>,
    ) -> Result<Vec<CommentId>, ClientError> {
        match self
            .review(ReviewRequest::AddComments {
                workspace,
                comments,
            })
            .await?
        {
            ReviewResponse::CommentsAdded { comments } => Ok(comments),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Replies to a comment, as the user.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn reply_to_comment(
        &self,
        workspace: WorkspaceId,
        comment: CommentId,
        body: impl Into<String>,
    ) -> Result<ReplyId, ClientError> {
        let request = ReviewRequest::ReplyToComment {
            workspace,
            comment,
            body: body.into(),
        };
        match self.review(request).await? {
            ReviewResponse::Replied { reply } => Ok(reply),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Resolves comments, or reopens them.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_resolved(
        &self,
        workspace: WorkspaceId,
        comments: Vec<CommentId>,
        resolved: bool,
    ) -> Result<Resolved, ClientError> {
        let request = ReviewRequest::SetResolved {
            workspace,
            comments,
            resolved,
        };
        match self.review(request).await? {
            ReviewResponse::Resolved { changed, not_found } => Ok(Resolved { changed, not_found }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Deletes a comment with its thread.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn delete_comment(
        &self,
        workspace: WorkspaceId,
        comment: CommentId,
    ) -> Result<(), ClientError> {
        self.review_done(ReviewRequest::DeleteComment { workspace, comment })
            .await
    }

    /// Threads or a diff as Markdown documents, for a chat.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn render_documents(
        &self,
        workspace: WorkspaceId,
        selection: DocumentSelection,
    ) -> Result<Documents, ClientError> {
        let request = ReviewRequest::RenderDocuments {
            workspace,
            selection,
        };
        match self.review(request).await? {
            ReviewResponse::Documents { documents, capped } => Ok(Documents { documents, capped }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Adds a todo.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn add_todo(
        &self,
        workspace: WorkspaceId,
        text: impl Into<String>,
    ) -> Result<TodoId, ClientError> {
        let request = ReviewRequest::AddTodo {
            workspace,
            text: text.into(),
        };
        match self.review(request).await? {
            ReviewResponse::TodoAdded { todo } => Ok(todo),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Ticks or unticks a todo.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_todo_done(
        &self,
        workspace: WorkspaceId,
        todo: TodoId,
        done: bool,
    ) -> Result<(), ClientError> {
        self.review_done(ReviewRequest::SetTodoDone {
            workspace,
            todo,
            done,
        })
        .await
    }

    /// Removes a todo.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn remove_todo(
        &self,
        workspace: WorkspaceId,
        todo: TodoId,
    ) -> Result<(), ClientError> {
        self.review_done(ReviewRequest::RemoveTodo { workspace, todo })
            .await
    }
}

/// The pull request's requests: refresh, push, the actions, merge.
impl Client {
    /// Asks GitHub about the pull request now.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn refresh_pull_request(&self, workspace: WorkspaceId) -> Result<(), ClientError> {
        self.review_done(ReviewRequest::RefreshPullRequest { workspace })
            .await
    }

    /// The app's window became active, showing `workspace`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn app_focused(&self, workspace: Option<WorkspaceId>) -> Result<(), ClientError> {
        self.review_done(ReviewRequest::AppFocused { workspace })
            .await
    }

    /// Pushes the branch; whether this push set its upstream.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn push(&self, workspace: WorkspaceId) -> Result<bool, ClientError> {
        match self.review(ReviewRequest::Push { workspace }).await? {
            ReviewResponse::Pushed { set_upstream } => Ok(set_upstream),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends an agent a review action's prompt: to `session`, or a new
    /// Session, which takes `new_id` when it is some.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn send_action(
        &self,
        workspace: WorkspaceId,
        session: Option<SessionId>,
        new_id: Option<SessionId>,
        action: PromptAction,
    ) -> Result<ActionSent, ClientError> {
        let request = ReviewRequest::SendAction {
            workspace,
            session,
            new_id,
            action,
        };
        match self.review(request).await? {
            ReviewResponse::ActionSent {
                session,
                disposition,
            } => Ok(ActionSent {
                session,
                disposition,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The GitHub compare page for base...head.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn compare_url(&self, workspace: WorkspaceId) -> Result<String, ClientError> {
        match self.review(ReviewRequest::CompareUrl { workspace }).await? {
            ReviewResponse::Url { url } => Ok(url),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Takes the pull request out of draft.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn mark_ready(&self, workspace: WorkspaceId) -> Result<(), ClientError> {
        self.review_done(ReviewRequest::MarkReady { workspace })
            .await
    }

    /// The merge dialog's summary.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn preview_merge(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Box<MergePreview>, ClientError> {
        match self
            .review(ReviewRequest::PreviewMerge { workspace })
            .await?
        {
            ReviewResponse::MergePreview { preview } => Ok(preview),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Merges the pull request, if its head is still `expected_head`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn merge_pull_request(
        &self,
        workspace: WorkspaceId,
        method: MergeMethod,
        override_checks: bool,
        expected_head: CommitId,
    ) -> Result<MergeOutcome, ClientError> {
        let request = ReviewRequest::MergePullRequest {
            workspace,
            method,
            override_checks,
            expected_head,
        };
        match self.review(request).await? {
            ReviewResponse::Merged { outcome } => Ok(outcome),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn review(&self, request: ReviewRequest) -> Result<ReviewResponse, ClientError> {
        match self.request(Request::Review(request)).await? {
            Response::Review(response) => Ok(response),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn review_done(&self, request: ReviewRequest) -> Result<(), ClientError> {
        self.done(Request::Review(request)).await
    }
}
