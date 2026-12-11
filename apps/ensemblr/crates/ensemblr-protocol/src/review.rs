//! Phase 10's part of the wire: review, diff and pull requests. Each shared
//! enum takes one variant that holds this phase's own, tagged by `review`:
//! [`crate::Request::Review`], [`crate::Response::Review`],
//! [`crate::Update::Review`] and [`crate::Failure::Review`].
//!
//! - `changes`: change lists, diffs, texts, words, the file tree, discard
//!   and conflicts (Builder A's side).
//! - `checks`: comments, todos, the pull request and its checks, merging
//!   (Builder B's side).
//! - `request`, `response`, `failure`: the sub-enums.
//!
//! Four requests open subscriptions: [`ReviewRequest::SubscribeChanges`],
//! [`ReviewRequest::SubscribeFiles`], [`ReviewRequest::SubscribeReview`]
//! and [`ReviewRequest::SubscribeChecks`]. Each update carries the whole
//! value, the latest per frame (ADR 0108); a files one says only that the
//! worktree's entries moved. A
//! subscription doesn't open the Workspace: the app follows its detail
//! too, which keeps its watcher running.

mod changes;
mod checks;
mod failure;
mod request;
mod response;

pub use changes::{
    ChangeList, ChangesProblem, CommitInfo, ConflictDiff, ConflictKind, ConflictList, DiffKey,
    DirEntry, DirEntryKind, DirListing, DiscardPreview, DiscardScope, DiscardToken, FileDiff,
    FileRef, GitOperation, HunkWords, LineWords, SideText, TextAnswer, TextMeta, TextRef,
};
pub use checks::{
    ChecksView, ChecksWant, CommentView, DocumentSelection, GitStatusView, GithubThreads,
    NewComment, RefreshFailure, RefreshProblem, ReviewView,
};
pub use ensemblr_core::review::merge::GitlabMergePolicy;
pub use failure::{MergeRefusal, PushRejection, ReviewFailure, ReviewGh, ReviewGit, ReviewGlab};
pub use request::ReviewRequest;
pub use response::{ReviewResponse, ReviewUpdate};
