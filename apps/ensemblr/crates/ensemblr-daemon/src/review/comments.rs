//! Builder B: Review comments and todos. Comments are events, written
//! through `review::record` with the author the caller is (the user's
//! requests here, an agent's from phase 12's Origin), never one an argument
//! claims; where each sits is worked out on this Machine and kept in
//! `comment_positions`, and relocated when its file changes. GitHub's
//! threads come from `github`, read-only. Plan §2.4, §2.5.
//!
//! B declares its own submodules here (`comments/*.rs`).
#![expect(
    clippy::unused_async,
    reason = "step 0: Builder B writes these; delete this with the last stub"
)]
#![expect(
    dead_code,
    reason = "step 0: phase 12 calls these; delete this when nothing is left unused"
)]

use std::sync::Arc;

use ensemblr_core::review::CommentId;
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_protocol::{
    CommentView, Failure, NewComment, Response, ReviewRequest, ReviewResponse,
};

use crate::outbox::Subscriber;
use crate::shared::Shared;
use crate::watch::Batch;

/// Builder B's state for comments: where each sits, as last worked out.
#[derive(Debug, Default)]
pub(crate) struct Comments {}

/// What a resolve or reopen did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Resolved {
    /// The comments that changed.
    pub(crate) changed: Vec<CommentId>,
    /// The ones that couldn't, in one bucket: unknown, another Workspace's,
    /// deleted, or (one way) already resolved.
    pub(crate) not_found: Vec<CommentId>,
}

/// Answers `AddComments`, `ReplyToComment`, `SetResolved`,
/// `DeleteComment`, `RenderDocuments`, `AddTodo`, `SetTodoDone` and
/// `RemoveTodo`, as the user; anything else is `Unsupported`.
pub(crate) async fn handle(
    _shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    drop(request);
    Err(Failure::Unsupported)
}

/// Opens a review subscription: follows `Topic::Review(workspace)` and
/// answers `ReviewSubscribed`.
pub(crate) async fn subscribe(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    subscriber: Subscriber,
) -> Result<ReviewResponse, Failure> {
    drop(subscriber);
    Err(Failure::Unsupported)
}

/// `workspace`'s worker saw `batch`: relocates the comments on its paths
/// (and the old side's after a base move), and puts the review when a
/// placement changed.
pub(crate) fn observe(_shared: &Arc<Shared>, _workspace: WorkspaceId, _batch: &Batch) {}

/// Writes `comments` by `author`: 1 to 50, each body 1 to 4,000
/// characters, each line in its file. Their ids, in order.
pub(crate) async fn add(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    author: CommentAuthor,
    comments: Vec<NewComment>,
) -> Result<Vec<CommentId>, Failure> {
    drop((author, comments));
    Err(Failure::Unsupported)
}

/// Resolves `comments` as `by`. `one_way` (an agent) only resolves: an id
/// already resolved lands in `not_found` with the unknown ones. Without it
/// (the user), `resolved: false` reopens; that is
/// `ReviewRequest::SetResolved`'s path.
pub(crate) async fn resolve(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    comments: Vec<CommentId>,
    by: CommentAuthor,
    _one_way: bool,
) -> Result<Resolved, Failure> {
    drop((comments, by));
    Err(Failure::Unsupported)
}

/// The Workspace's comments, on `path` only if given, unresolved first;
/// GitHub's only with `include_github` (phase 12 leaves them out, as
/// Ensemblr 0.2 did).
pub(crate) async fn list(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _path: Option<&RepoPath>,
    _include_github: bool,
) -> Result<Vec<CommentView>, Failure> {
    Err(Failure::Unsupported)
}
