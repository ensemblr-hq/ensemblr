//! What a client asks of review, diff and pull requests:
//! [`crate::Request::Review`].

use std::ops::Range;

use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_core::review::{CommentId, CommitId, ContentHash, DiffSource, TodoId};
use ensemblr_core::{RepoPath, SessionId, WorkspaceId, WorktreeId};
use serde::{Deserialize, Serialize};

use super::changes::{DiffKey, DiscardScope, DiscardToken, TextRef};
use super::checks::{ChecksWant, DocumentSelection, NewComment};

/// A request. The comment on each names the answer: a
/// [`super::ReviewResponse`] inside [`crate::Response::Review`], or
/// [`crate::Response::Done`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "review", rename_all = "snake_case")]
pub enum ReviewRequest {
    /// Follow one source's change list → `changes_subscribed`, then
    /// `changes` updates.
    SubscribeChanges {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The source.
        source: DiffSource,
        /// The Child worktree to read instead of the root (ADR 0205).
        #[serde(default)]
        worktree: Option<WorktreeId>,
    },
    /// The commits on the branch since the merge base, newest first, for
    /// the source menu → `commits`.
    ListCommits {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The most to list.
        limit: u32,
        /// The Child worktree to read instead of the root (ADR 0205).
        #[serde(default)]
        worktree: Option<WorktreeId>,
    },
    /// One file's diff → `file_diff`.
    ReadFileDiff {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The source.
        source: DiffSource,
        /// The file.
        path: RepoPath,
        /// The texts the client holds already, which the answer leaves
        /// out.
        #[serde(default)]
        have: Vec<ContentHash>,
        /// The Child worktree to read instead of the root (ADR 0205).
        #[serde(default)]
        worktree: Option<WorktreeId>,
    },
    /// The word diffs of some hunks of a diff, those near the viewport →
    /// `words`.
    ReadWords {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The diff.
        key: DiffKey,
        /// The hunks, by index.
        hunks: Range<u32>,
    },
    /// A text → `text`.
    ReadText {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What to read.
        text: TextRef,
        /// The Child worktree to read instead of the root (ADR 0205, 0248).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<WorktreeId>,
    },
    /// Mark a file viewed as it is now, or take the mark off → `done`.
    SetViewed {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The file.
        path: RepoPath,
        /// Viewed or not.
        viewed: bool,
    },
    /// What a discard would do → `discard_preview`.
    PreviewDiscard {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What to discard.
        scope: DiscardScope,
    },
    /// Discard, if nothing changed since the preview → `discarded`, or
    /// `discard_stale`.
    Discard {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What to discard.
        scope: DiscardScope,
        /// The preview's token.
        token: DiscardToken,
    },
    /// A page of a directory of the worktree, ignored entries included →
    /// `directory`.
    ListDirectory {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The directory; `None` for the root.
        dir: Option<RepoPath>,
        /// Entries to skip.
        offset: u32,
        /// The most to list, at most 500.
        limit: u32,
        /// The Child worktree to read instead of the root (ADR 0205, 0248).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<WorktreeId>,
    },
    /// Which of `paths` git leaves out of the worktree: ignored, or under
    /// an ignored directory, and not tracked → `ignored`.
    IgnoredPaths {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The paths, at most 500.
        paths: Vec<RepoPath>,
        /// The Child worktree to read instead of the root (ADR 0205, 0248).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<WorktreeId>,
    },
    /// Which of the paths name regular files in the selected worktree → `existing`.
    ExistingFiles {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The paths, at most 500.
        paths: Vec<RepoPath>,
        /// The Child worktree to check instead of the root.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<WorktreeId>,
    },
    /// Follow the worktree's files and folders → `files_subscribed`, then
    /// a `files` update whenever one appears, goes or is renamed outside
    /// the folders git ignores, so All files lists again. The app holds it
    /// only while All files shows. With a `worktree`, the files of that
    /// Child worktree instead, sent again as its changes are (ADR 0248).
    SubscribeFiles {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Child worktree to read instead of the root (ADR 0205, 0248).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<WorktreeId>,
    },
    /// The Workspace's conflicts → `conflicts`.
    ListConflicts {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// One conflicted file, ours against theirs → `conflict`.
    ReadConflict {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The file.
        path: RepoPath,
        /// The texts the client holds already.
        #[serde(default)]
        have: Vec<ContentHash>,
    },
    /// Follow the Workspace's comments and todos → `review_subscribed`,
    /// then `review` updates.
    SubscribeReview {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Write comments, as the user → `comments_added`.
    AddComments {
        /// The Workspace.
        workspace: WorkspaceId,
        /// 1 to 50 of them.
        comments: Vec<NewComment>,
    },
    /// Reply to a comment, as the user → `replied`.
    ReplyToComment {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The comment.
        comment: CommentId,
        /// The reply.
        body: String,
    },
    /// Resolve comments, or reopen them → `resolved`.
    SetResolved {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The comments.
        comments: Vec<CommentId>,
        /// Resolved or reopened.
        resolved: bool,
    },
    /// Delete a comment with its thread → `done`.
    DeleteComment {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The comment.
        comment: CommentId,
    },
    /// Threads or a diff as Markdown documents, for a chat's Attachments
    /// (phase 8 stores them) → `documents`.
    RenderDocuments {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What to write out.
        selection: DocumentSelection,
    },
    /// Add a todo → `todo_added`.
    AddTodo {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What it says.
        text: String,
    },
    /// Tick or untick a todo → `done`.
    SetTodoDone {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The todo.
        todo: TodoId,
        /// Done or not.
        done: bool,
    },
    /// Remove a todo → `done`.
    RemoveTodo {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The todo.
        todo: TodoId,
    },
    /// Follow the Checks tab's pull request, checks, git status and
    /// conflicts → `checks_subscribed`, then `checks` updates. The app holds
    /// it only while Checks shows; opening it refreshes a snapshot older
    /// than 15 s.
    SubscribeChecks {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What the client shows now; a client that sends none wants
        /// everything, as before ADR 0241.
        #[serde(default)]
        want: ChecksWant,
    },
    /// Change what a followed Checks feed carries: the band needs the
    /// snapshot, the Checks tab and the review surface the threads, the
    /// Checks tab the deployments → `done`.
    SetChecksWant {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What is shown now.
        want: ChecksWant,
    },
    /// Ask the forge about the pull request now → `done`.
    RefreshPullRequest {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// The app's window became active, showing `workspace`: a hint to
    /// refresh it → `done`. Read as [`ReviewRequest::AppVisibility`] with
    /// `active: true`.
    AppFocused {
        /// The Workspace it shows.
        workspace: Option<WorkspaceId>,
    },
    /// Which Workspace this connection's window shows and whether the
    /// window is active; the daemon probes the shown one more often and
    /// forgets this when the connection ends (ADR 0241) → `done`.
    AppVisibility {
        /// The Workspace shown; `None` when none is.
        workspace: Option<WorkspaceId>,
        /// Whether the window is active.
        active: bool,
    },
    /// `git push`, setting the upstream when there is none and the
    /// settings say to → `pushed`.
    Push {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Send an agent a review action's prompt: to `session`, or to a new
    /// Session when there is none → `action_sent`.
    SendAction {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The chat to send it to: the one in front, else the last visited.
        session: Option<SessionId>,
        /// The id the new Session takes when `session` is none, which no
        /// Session has; `None` lets the daemon pick. The app names it, so
        /// the draft tab in front becomes the Session's tab.
        #[serde(default)]
        new_id: Option<SessionId>,
        /// What to ask.
        action: PromptAction,
    },
    /// The forge's page for a new pull request from head into base, for Create PR
    /// manually →
    /// `url`.
    CompareUrl {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Take the pull request out of draft (`gh pr ready`, or GitLab's draft
    /// flag) → `done`.
    MarkReady {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// The merge dialog's summary, from a fresh refresh → `merge_preview`.
    PreviewMerge {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Merge the pull request, as the user → `merged`.
    MergePullRequest {
        /// The Workspace.
        workspace: WorkspaceId,
        /// How.
        method: MergeMethod,
        /// Merge despite failing or pending checks (`--admin`); repository
        /// policy may still refuse.
        override_checks: bool,
        /// The head the preview showed: a push since fails as
        /// `head_moved`.
        expected_head: CommitId,
    },
}

impl ReviewRequest {
    /// Whether it opens a subscription, so it goes through the
    /// connection's subscription lane.
    #[must_use]
    pub const fn subscribes(&self) -> bool {
        matches!(
            self,
            Self::SubscribeChanges { .. }
                | Self::SubscribeFiles { .. }
                | Self::SubscribeReview { .. }
                | Self::SubscribeChecks { .. }
        )
    }
}
