//! What the daemon answers review requests with, and what review
//! subscriptions are pushed: [`crate::Response::Review`] and
//! [`crate::Update::Review`].

use ensemblr_core::SessionId;
use ensemblr_core::followup::Disposition;
use ensemblr_core::review::comment::Document;
use ensemblr_core::review::merge::{MergeOutcome, MergePreview};
use ensemblr_core::review::{CommentId, ReplyId, TodoId};
use serde::{Deserialize, Serialize};

use super::changes::{
    ChangeList, CommitInfo, ConflictDiff, ConflictList, DirListing, DiscardPreview, FileDiff,
    HunkWords, TextAnswer,
};
use super::checks::{ChecksView, ReviewView};

/// An answer. [`super::ReviewRequest`] says which request gets which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "review", rename_all = "snake_case")]
pub enum ReviewResponse {
    /// A change list subscription opened.
    ChangesSubscribed {
        /// The list as it is now.
        list: ChangeList,
    },
    /// The branch's commits.
    Commits {
        /// Newest first.
        commits: Vec<CommitInfo>,
    },
    /// A file's diff.
    FileDiff {
        /// The diff.
        diff: Box<FileDiff>,
    },
    /// Word diffs.
    Words {
        /// One per hunk asked for that has changed lines.
        words: Vec<HunkWords>,
    },
    /// A text.
    Text {
        /// The text.
        text: Box<TextAnswer>,
    },
    /// What a discard would do.
    DiscardPreview {
        /// The preview.
        preview: DiscardPreview,
    },
    /// A discard was done.
    Discarded {
        /// Tracked files reverted.
        tracked: u32,
        /// Untracked files deleted.
        untracked: u32,
    },
    /// A page of a directory.
    Directory {
        /// The page.
        listing: DirListing,
    },
    /// The paths asked about that git leaves out of the worktree.
    Ignored {
        /// Those paths.
        paths: Vec<ensemblr_core::RepoPath>,
    },
    /// The requested paths that name regular files in the selected worktree.
    Existing {
        /// Those paths.
        paths: Vec<ensemblr_core::RepoPath>,
    },
    /// A files subscription opened: list what shows.
    FilesSubscribed,
    /// The Workspace's conflicts.
    Conflicts {
        /// The conflicts.
        conflicts: ConflictList,
    },
    /// One conflicted file.
    Conflict {
        /// Ours against theirs.
        conflict: Box<ConflictDiff>,
    },
    /// A review subscription opened.
    ReviewSubscribed {
        /// The comments and todos as they are now.
        view: Box<ReviewView>,
    },
    /// Comments were written.
    CommentsAdded {
        /// Their ids, in the order asked.
        comments: Vec<CommentId>,
    },
    /// A reply was written.
    Replied {
        /// Its id.
        reply: ReplyId,
    },
    /// Comments were resolved or reopened.
    Resolved {
        /// The ones that changed.
        changed: Vec<CommentId>,
        /// The ones that couldn't: unknown, another Workspace's, already as
        /// asked, or deleted, in one bucket (Ensemblr 0.2's agent shape).
        not_found: Vec<CommentId>,
    },
    /// Documents for a chat.
    Documents {
        /// The documents.
        documents: Vec<Document>,
        /// How many there were, when more than the cap of 10.
        capped: Option<u32>,
    },
    /// A todo was added.
    TodoAdded {
        /// Its id.
        todo: TodoId,
    },
    /// A checks subscription opened.
    ChecksSubscribed {
        /// The Checks tab as it is now.
        checks: Box<ChecksView>,
    },
    /// The branch was pushed.
    Pushed {
        /// Its upstream was set by this push.
        set_upstream: bool,
    },
    /// A review action's prompt was sent.
    ActionSent {
        /// The Session it went to: the one asked for, or a new one.
        session: SessionId,
        /// What the Session did with it.
        disposition: Disposition,
    },
    /// A link to open.
    Url {
        /// The link.
        url: String,
    },
    /// The merge dialog's summary.
    MergePreview {
        /// The summary.
        preview: Box<MergePreview>,
    },
    /// A merge.
    Merged {
        /// What it did.
        outcome: MergeOutcome,
    },
}

/// A change a review subscription covers: the whole value, the latest per
/// frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "review", rename_all = "snake_case")]
pub enum ReviewUpdate {
    /// A change list subscription's list.
    Changes {
        /// The list as it is now.
        list: ChangeList,
    },
    /// A files subscription's worktree: an entry appeared, went or was
    /// renamed since the last update, so list what shows again.
    Files,
    /// A review subscription's comments and todos.
    Review {
        /// As they are now.
        view: Box<ReviewView>,
    },
    /// A checks subscription's Checks tab.
    Checks {
        /// As it is now.
        checks: Box<ChecksView>,
    },
}
