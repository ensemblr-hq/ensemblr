//! Builder B: Review comments and todos. Comments are events, written
//! through `review::record` with the author the caller is (the user's
//! requests here, an agent's from phase 12's Origin), never one an argument
//! claims; where each sits is worked out on this Machine and kept in
//! `comment_positions`, and relocated when its file changes. GitHub's
//! threads come from `github`, read-only. Plan §2.4, §2.5.

mod documents;
mod positions;
#[cfg(test)]
mod tests;
mod todos;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use ensemblr_core::review::anchor::{Anchor, Placement};
use ensemblr_core::review::comment::{Comment, CommentAuthor, MAX_BATCH, MAX_BODY};
use ensemblr_core::review::pr::ForgeThread;
use ensemblr_core::review::{CommentId, ContentHash, LineHash, ReplyId, ReviewEvent};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_protocol::{
    CommentView, Failure, NewComment, Response, ReviewFailure, ReviewRequest, ReviewResponse,
    ReviewUpdate, ReviewView,
};
use tokio::sync::Mutex as AsyncMutex;

use self::positions::{Position, Positions};
use crate::outbox::Subscriber;
use crate::review::feeds::Topic;
use crate::review::{forge, records};
use crate::shared::Shared;
use crate::state::lock;
use crate::watch::Batch;

/// Builder B's state for comments: where each sits, as last worked out.
#[derive(Debug, Default)]
pub(crate) struct Comments {
    /// Each Workspace's positions, once read.
    positions: Mutex<Positions>,
    /// One relocation per Workspace at a time.
    relocating: Mutex<std::collections::HashMap<WorkspaceId, Arc<AsyncMutex<()>>>>,
}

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
    shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    let answer = match request {
        ReviewRequest::AddComments {
            workspace,
            comments,
        } => ReviewResponse::CommentsAdded {
            comments: add(shared, workspace, CommentAuthor::User, comments).await?,
        },
        ReviewRequest::ReplyToComment {
            workspace,
            comment,
            body,
        } => ReviewResponse::Replied {
            reply: reply(shared, workspace, comment, body, CommentAuthor::User).await?,
        },
        ReviewRequest::SetResolved {
            workspace,
            comments,
            resolved,
        } => {
            let Resolved { changed, not_found } = if resolved {
                resolve(shared, workspace, comments, CommentAuthor::User, false).await?
            } else {
                reopen(shared, workspace, comments).await?
            };
            ReviewResponse::Resolved { changed, not_found }
        }
        ReviewRequest::DeleteComment { workspace, comment } => {
            delete(shared, workspace, comment).await?;
            return Ok(Response::Done);
        }
        ReviewRequest::RenderDocuments {
            workspace,
            selection,
        } => {
            let (documents, capped) = documents::render(shared, workspace, selection).await?;
            ReviewResponse::Documents { documents, capped }
        }
        request => return todos::handle(shared, request).await,
    };
    Ok(Response::Review(answer))
}

/// Opens a review subscription: follows `Topic::Review(workspace)` and
/// answers `ReviewSubscribed`.
pub(crate) async fn subscribe(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    subscriber: Subscriber,
) -> Result<ReviewResponse, Failure> {
    known(shared, workspace)?;
    shared
        .review
        .feeds
        .follow(Topic::Review(workspace), subscriber);
    Ok(ReviewResponse::ReviewSubscribed {
        view: Box::new(view(shared, workspace).await),
    })
}

/// `workspace`'s worker saw `batch`: relocates the comments on its paths
/// (and the old side's after a base move), and puts the review when a
/// placement changed.
pub(crate) fn observe(shared: &Arc<Shared>, workspace: WorkspaceId, batch: &Batch) {
    let (paths, everything, base) = (batch.paths.clone(), batch.rescan, batch.refs);
    let any = shared.review.records.read(workspace, |state| {
        state
            .comments
            .values()
            .any(|comment| everything || base || positions::touches(&paths, comment))
    });
    if !any {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let loaded = positions::load(&shared, workspace).await;
        let moved = positions::relocate(&shared, workspace, |comment| {
            everything
                || positions::touches(&paths, comment)
                || (base && comment.anchor.side == ensemblr_core::review::anchor::Side::Old)
        })
        .await;
        if loaded || moved {
            put(&shared, workspace).await;
        }
    });
}

/// Fails unless `workspace` is one the daemon knows.
fn known(shared: &Shared, workspace: WorkspaceId) -> Result<(), Failure> {
    if shared.state.records().workspaces.contains_key(&workspace) {
        Ok(())
    } else {
        Err(Failure::UnknownWorkspace { workspace })
    }
}

/// Fails unless `body` has something in it and at most `max` characters.
pub(super) fn checked(body: &str, max: usize) -> Result<(), Failure> {
    if body.trim().is_empty() {
        return Err(Failure::Review(ReviewFailure::EmptyBody));
    }
    if body.chars().count() > max {
        return Err(Failure::Review(ReviewFailure::BodyTooLong {
            max: u32::try_from(max).unwrap_or(u32::MAX),
        }));
    }
    Ok(())
}

/// Records `event` about `workspace`, with nothing local.
pub(super) fn write(
    shared: &Shared,
    workspace: WorkspaceId,
    event: ReviewEvent,
) -> Result<(), Failure> {
    records::record(shared, workspace, event, |_| Ok(()))
}

/// Milliseconds since the Unix epoch, now.
pub(super) fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Writes `comments` by `author`: 1 to 50, each body 1 to 4,000
/// characters, each line in its file. Their ids, in order.
pub(crate) async fn add(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    author: CommentAuthor,
    comments: Vec<NewComment>,
) -> Result<Vec<CommentId>, Failure> {
    known(shared, workspace)?;
    if comments.len() > MAX_BATCH {
        return Err(Failure::Review(ReviewFailure::TooManyComments {
            max: u32::try_from(MAX_BATCH).unwrap_or(u32::MAX),
        }));
    }
    if comments.is_empty() {
        return Err(Failure::InvalidRequest {
            field: "comments".to_owned(),
        });
    }
    for comment in &comments {
        checked(&comment.body, MAX_BODY)?;
    }
    let mut planned = Vec::with_capacity(comments.len());
    for comment in comments {
        let anchor = anchor_of(shared, workspace, &comment).await?;
        planned.push((CommentId::from_uuid(uuid::Uuid::now_v7()), comment, anchor));
    }
    positions::load(shared, workspace).await;
    let at = now();
    let mut ids = Vec::with_capacity(planned.len());
    for (id, comment, anchor) in planned {
        let position = Position::written(anchor.content, comment.line);
        let event = ReviewEvent::CommentAdded {
            comment: id,
            path: comment.path,
            anchor,
            body: comment.body,
            author: author.clone(),
            at,
        };
        records::record(shared, workspace, event, |sql| {
            positions::put(sql, workspace, id, &position)
        })?;
        lock(&shared.review.comments.positions)
            .entry(workspace)
            .or_default()
            .insert(id, position);
        ids.push(id);
    }
    put(shared, workspace).await;
    Ok(ids)
}

/// The anchor of `comment`, from its side's text as it is now.
async fn anchor_of(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    comment: &NewComment,
) -> Result<Anchor, Failure> {
    let text = positions::side_text(shared, workspace, comment.side, &comment.path)
        .await?
        .ok_or_else(|| {
            Failure::Review(ReviewFailure::NotAFile {
                path: comment.path.clone(),
            })
        })?;
    let lines: Vec<&str> = text.text.lines().collect();
    if let Some(line) = comment.line
        && usize::try_from(line).is_ok_and(|line| line >= lines.len())
    {
        return Err(Failure::Review(ReviewFailure::LineOutOfRange {
            line,
            lines: u32::try_from(lines.len()).unwrap_or(u32::MAX),
        }));
    }
    Ok(ensemblr_core::review::anchor::anchor(
        comment.side,
        comment.line,
        text.hash,
        &lines,
    ))
}

/// Replies to `comment` as `author`. The reply's id.
async fn reply(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    comment: CommentId,
    body: String,
    author: CommentAuthor,
) -> Result<ReplyId, Failure> {
    checked(&body, MAX_BODY)?;
    exists(shared, workspace, comment)?;
    let reply = ReplyId::from_uuid(uuid::Uuid::now_v7());
    let event = ReviewEvent::CommentReplied {
        comment,
        reply,
        body,
        author,
        at: now(),
    };
    write(shared, workspace, event)?;
    put(shared, workspace).await;
    Ok(reply)
}

/// Fails unless `workspace` has `comment`.
fn exists(shared: &Shared, workspace: WorkspaceId, comment: CommentId) -> Result<(), Failure> {
    known(shared, workspace)?;
    if shared
        .review
        .records
        .read(workspace, |state| state.comments.contains_key(&comment))
    {
        Ok(())
    } else {
        Err(Failure::Review(ReviewFailure::UnknownComment { comment }))
    }
}

/// Resolves `comments` as `by`. `one_way` (an agent) only resolves: an id
/// already resolved lands in `not_found` with the unknown ones. Without it
/// (the user), `resolved: false` reopens; that is
/// `ReviewRequest::SetResolved`'s path.
pub(crate) async fn resolve(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    comments: Vec<CommentId>,
    by: CommentAuthor,
    one_way: bool,
) -> Result<Resolved, Failure> {
    known(shared, workspace)?;
    tracing::debug!(%workspace, one_way, count = comments.len(), "resolving comments");
    let at = now();
    change(shared, workspace, comments, |comment, resolved| {
        (!resolved).then(|| ReviewEvent::CommentResolved {
            comment,
            by: by.clone(),
            at,
        })
    })
    .await
}

/// Reopens the user's resolved `comments`.
async fn reopen(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    comments: Vec<CommentId>,
) -> Result<Resolved, Failure> {
    known(shared, workspace)?;
    change(shared, workspace, comments, |comment, resolved| {
        resolved.then_some(ReviewEvent::CommentReopened { comment })
    })
    .await
}

/// Records, for each of `comments` that exists, the event `event` makes of
/// it and whether it is resolved now; an id unknown, or one `event` leaves
/// alone, is `not_found`.
async fn change(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    comments: Vec<CommentId>,
    event: impl Fn(CommentId, bool) -> Option<ReviewEvent>,
) -> Result<Resolved, Failure> {
    let mut outcome = Resolved::default();
    let mut seen = BTreeSet::new();
    for comment in comments {
        if !seen.insert(comment) {
            continue;
        }
        let resolved = shared.review.records.read(workspace, |state| {
            state
                .comments
                .get(&comment)
                .map(|known| known.resolved.is_some())
        });
        match resolved.and_then(|resolved| event(comment, resolved)) {
            Some(event) => {
                write(shared, workspace, event)?;
                outcome.changed.push(comment);
            }
            None => outcome.not_found.push(comment),
        }
    }
    if !outcome.changed.is_empty() {
        put(shared, workspace).await;
    }
    Ok(outcome)
}

/// Deletes `comment` with its thread.
async fn delete(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    comment: CommentId,
) -> Result<(), Failure> {
    exists(shared, workspace, comment)?;
    records::record(
        shared,
        workspace,
        ReviewEvent::CommentDeleted { comment },
        |sql| positions::forget(sql, comment),
    )?;
    if let Some(positions) = lock(&shared.review.comments.positions).get_mut(&workspace) {
        positions.remove(&comment);
    }
    put(shared, workspace).await;
    Ok(())
}

/// The Workspace's comments, on `path` only if given, unresolved first;
/// GitHub's only with `include_github` (phase 12 leaves them out, as
/// Ensemblr 0.2 did).
pub(crate) async fn list(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    path: Option<&RepoPath>,
    include_github: bool,
) -> Result<Vec<CommentView>, Failure> {
    known(shared, workspace)?;
    positions::load(shared, workspace).await;
    let mut views: Vec<CommentView> = shared.review.records.read(workspace, |state| {
        state
            .comments
            .values()
            .filter(|comment| path.is_none_or(|path| comment.path == *path))
            .map(|comment| CommentView {
                placement: positions::placement(shared, workspace, comment),
                comment: comment.clone(),
            })
            .collect()
    });
    if include_github {
        let threads = forge::threads(shared, workspace).await.threads;
        views.extend(
            threads
                .iter()
                .filter_map(github_view)
                .filter(|view| path.is_none_or(|path| view.comment.path == *path)),
        );
    }
    // Ids are UUID v7: their order is the order they were written.
    views.sort_by_key(|view| {
        (
            view.comment.resolved.is_some(),
            view.comment.at,
            view.comment.id,
        )
    });
    Ok(views)
}

/// A GitHub thread as a comment, read-only: its id derived from its first
/// comment's link, so it is the same on every read.
fn github_view(thread: &ForgeThread) -> Option<CommentView> {
    let path = thread.path.clone()?;
    let first = thread.comments.first()?;
    let high = LineHash::of(&first.url).0;
    let low = LineHash::of(&format!("{}#github", first.url)).0;
    let id = CommentId::from_uuid(uuid::Uuid::from_u64_pair(high, low));
    let author = |comment: &ensemblr_core::review::pr::ForgeComment| CommentAuthor::Github {
        login: comment.login.clone(),
        url: comment.url.clone(),
    };
    let comment = Comment {
        id,
        path,
        anchor: Anchor {
            side: thread.side,
            line: thread.line,
            content: ContentHash::from_bytes([0; 20]),
            line_hash: None,
            before: Vec::new(),
            after: Vec::new(),
            excerpt: String::new(),
        },
        body: first.body.clone(),
        author: author(first),
        at: first.at,
        replies: thread
            .comments
            .iter()
            .skip(1)
            .enumerate()
            .map(|(index, reply)| ensemblr_core::review::comment::Reply {
                id: ReplyId::from_uuid(uuid::Uuid::from_u64_pair(
                    high,
                    low ^ u64::try_from(index + 1).unwrap_or(u64::MAX),
                )),
                body: reply.body.clone(),
                author: author(reply),
                at: reply.at,
            })
            .collect(),
        resolved: thread
            .resolved
            .then(|| ensemblr_core::review::comment::Resolution {
                by: author(first),
                at: first.at,
            }),
    };
    let placement = match thread.line {
        Some(line) if !thread.outdated => Placement::At { line },
        _ => Placement::Outdated,
    };
    Some(CommentView { comment, placement })
}

/// `workspace`'s comments and todos as they are now.
async fn view(shared: &Arc<Shared>, workspace: WorkspaceId) -> ReviewView {
    let comments = list(shared, workspace, None, false)
        .await
        .unwrap_or_default();
    ReviewView {
        comments,
        github: forge::threads(shared, workspace).await,
        todos: shared
            .review
            .records
            .read(workspace, |state| state.todos.clone()),
    }
}

/// Sends `workspace`'s review to its followers, if it has any.
pub(in crate::review) async fn put(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let review = move || async move {
        ReviewUpdate::Review {
            view: Box::new(view(shared, workspace).await),
        }
    };
    put_followed(shared, Topic::Review(workspace), review).await;
}

/// Sends `topic`'s followers what `update` builds, built only if it has any.
// A closure, not a future: a future argument is held twice while awaited.
pub(in crate::review) async fn put_followed<F: Future<Output = ReviewUpdate>>(
    shared: &Shared,
    topic: Topic,
    update: impl FnOnce() -> F,
) {
    if shared.review.feeds.followed(&topic) {
        shared.review.feeds.put(topic, update().await);
    }
}
