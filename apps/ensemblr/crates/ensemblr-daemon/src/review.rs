//! Review, diff and pull requests (phase 10): change lists and diffs from
//! the same computation as phase 4's change stats, texts and the file tree,
//! discard and conflicts; Review comments, Viewed marks and todos as
//! events; the pull request, its checks and the GitHub monitor that keeps
//! them fresh; push, merge and the close-out after a merge; and the prompts
//! the review actions send an agent.
//!
//! Every request comes through [`handle`], every subscription through
//! [`subscribe`]; the daemon tells it what happens through the hooks
//! below. The phase 10 contracts say which Builder owns each file:
//!
//! - this file, `feeds` (the four subscriptions, latest value per frame),
//!   `records` (each Workspace's [`ReviewState`], folded from the log) and
//!   `run` (starting `git` and `gh`): step 0's;
//! - `changes` and anything it declares: Builder A (change lists, diffs,
//!   texts, words, the file tree, discard, conflicts, the patch text phase
//!   12 reads);
//! - `comments`, `forge`, `merge` and anything they declare: Builder B.
//!
//! [`ReviewState`]: ensemblr_core::review::ReviewState

// Phase 12's control ops read and write through these three directly.
pub(crate) mod changes;
pub(crate) mod comments;
mod feeds;
mod forge;
pub(crate) mod merge;
pub(crate) mod records;
pub(crate) mod run;

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::timeline::EntryKind;
use ensemblr_protocol::{
    Failure, RequestId, Response, ReviewRequest, ReviewResponse, ReviewUpdate,
};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::stats::Stats;
use crate::watch::Batch;
use crate::workspaces;

// Continue (ADR 0156) reads the merged pull request and leaves it behind.
pub(crate) use forge::{
    current as current_pr, left_branch, open_in_an_app, request_commits, retarget,
    send as send_action,
};

/// Invalidates the cached forge answer and review presentation, and schedules
/// fresh forge reads, for every Workspace belonging to `project` in the daemon
/// state `shared`.
/// Returns immediately after notifying followed Checks feeds and queueing refreshes.
pub(crate) fn project_forge_changed(shared: &Arc<Shared>, project: ensemblr_core::ProjectId) {
    forge::forget_repo(shared, project);
    let workspaces: Vec<_> = shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| entry.workspace.project == project)
        .map(|entry| entry.workspace.id)
        .collect();
    for workspace in workspaces {
        forge::worktree_changed(shared, workspace, false);
        forge::poke(shared, workspace);
    }
}

/// Phase 10's local tables, never synced (ADR 0113): where each comment
/// sits on this Machine, the last pull request snapshot and GitHub's
/// threads per Workspace, and each Project's GitHub repository facts.
/// Values are JSON; `fetched_at` and the like are milliseconds since the
/// Unix epoch.
pub(crate) const LOCAL: &str = r"
CREATE TABLE comment_positions (
    comment TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    content TEXT NOT NULL,
    line INTEGER,
    placement TEXT NOT NULL
) STRICT;

CREATE TABLE pr_snapshots (
    workspace TEXT PRIMARY KEY,
    snapshot TEXT NOT NULL,
    fetched_at INTEGER NOT NULL,
    checks_seen_at INTEGER,
    failure TEXT
) STRICT;

CREATE TABLE github_threads (
    workspace TEXT PRIMARY KEY,
    threads TEXT NOT NULL,
    fetched_at INTEGER NOT NULL
) STRICT;

CREATE TABLE repo_github (
    project TEXT PRIMARY KEY,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    url TEXT NOT NULL,
    merge_methods TEXT NOT NULL,
    fetched_at INTEGER NOT NULL
) STRICT;
";

/// Phase 27 (ADR 0239): `repo_github` becomes `forge_repo`, which holds both
/// forges' repositories: the forge, the host, the path, GitLab's numeric
/// project id, the web page, the merge methods and a GitLab project's merge
/// policy as JSON, the capabilities found as JSON, and when it was read.
/// Rows carry over as GitHub's. After this the store can't go back to a
/// daemon that reads `repo_github`.
pub(crate) const LOCAL_FORGE: &str = r"
CREATE TABLE forge_repo (
    project TEXT PRIMARY KEY,
    forge TEXT NOT NULL,
    host TEXT NOT NULL,
    path TEXT NOT NULL,
    project_id INTEGER,
    web_url TEXT NOT NULL,
    merge_methods TEXT NOT NULL,
    merge_policy TEXT,
    capabilities TEXT NOT NULL,
    fetched_at INTEGER NOT NULL
) STRICT;

INSERT INTO forge_repo
    (project, forge, host, path, project_id, web_url, merge_methods, merge_policy, capabilities,
     fetched_at)
SELECT project, 'github', 'github.com', owner || '/' || name, NULL, url, merge_methods, NULL,
       '{}', fetched_at
FROM repo_github;

DROP TABLE repo_github;
";

/// What review keeps while the daemon runs.
#[derive(Debug)]
pub(crate) struct Review {
    /// The four subscriptions.
    pub(crate) feeds: feeds::Feeds,
    /// Each Workspace's review, folded from the log.
    pub(crate) records: records::Records,
    /// Builder A's: caches, the engine, each open Workspace's sources.
    pub(crate) changes: changes::Changes,
    /// Builder B's: where comments sit.
    pub(crate) comments: comments::Comments,
    /// Builder B's: the PR monitor, its snapshots and its one timer.
    pub(crate) forge: forge::Monitor,
    /// The hosts `glab` is signed in to (ADR 0239).
    pub(crate) hosts: crate::forge::Hosts,
    /// Builder B's: merges and close-outs in flight, and the issue ports.
    pub(crate) merge: merge::Merges,
}

impl Review {
    /// Nothing followed, nothing folded yet. Call it inside a tokio
    /// runtime.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            feeds: feeds::Feeds::new(),
            records: records::Records::default(),
            changes: changes::Changes::new(config),
            comments: comments::Comments::default(),
            forge: forge::Monitor::new(),
            hosts: crate::forge::Hosts::default(),
            merge: merge::Merges::new(),
        }
    }
}

/// Answers the one-off review `request` against the daemon's `shared` state.
/// The connection sends a subscription to `subscribe` instead.
///
/// # Errors
///
/// Refuses subscription requests and propagates the handler's failure.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    match request {
        ReviewRequest::SubscribeChanges { .. }
        | ReviewRequest::SubscribeFiles { .. }
        | ReviewRequest::SubscribeReview { .. }
        | ReviewRequest::SubscribeChecks { .. } => Err(Failure::Unsupported),
        request @ (ReviewRequest::ListCommits { .. }
        | ReviewRequest::ReadFileDiff { .. }
        | ReviewRequest::ReadWords { .. }
        | ReviewRequest::ReadText { .. }
        | ReviewRequest::SetViewed { .. }
        | ReviewRequest::PreviewDiscard { .. }
        | ReviewRequest::Discard { .. }
        | ReviewRequest::ListDirectory { .. }
        | ReviewRequest::IgnoredPaths { .. }
        | ReviewRequest::ExistingFiles { .. }
        | ReviewRequest::ListConflicts { .. }
        | ReviewRequest::ReadConflict { .. }) => changes::handle(shared, request).await,
        request @ (ReviewRequest::AddComments { .. }
        | ReviewRequest::ReplyToComment { .. }
        | ReviewRequest::SetResolved { .. }
        | ReviewRequest::DeleteComment { .. }
        | ReviewRequest::RenderDocuments { .. }
        | ReviewRequest::AddTodo { .. }
        | ReviewRequest::SetTodoDone { .. }
        | ReviewRequest::RemoveTodo { .. }) => comments::handle(shared, request).await,
        request @ (ReviewRequest::RefreshPullRequest { .. }
        | ReviewRequest::SetChecksWant { .. }
        | ReviewRequest::AppVisibility { .. }
        | ReviewRequest::Push { .. }
        | ReviewRequest::SendAction { .. }
        | ReviewRequest::CompareUrl { .. }
        | ReviewRequest::MarkReady { .. }
        | ReviewRequest::PreviewMerge { .. }
        | ReviewRequest::MergePullRequest { .. }) => forge::handle(shared, request).await,
    }
}

/// Opens one of the four subscriptions: the value as it is now, and the
/// latest per frame after it through `feeds::Feeds`.
pub(crate) async fn subscribe(
    shared: &Arc<Shared>,
    request: ReviewRequest,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    let opened = match request {
        ReviewRequest::SubscribeChanges {
            workspace,
            source,
            worktree: Some(worktree),
        } => changes::child::subscribe(shared, workspace, worktree, source, subscriber).await?,
        ReviewRequest::SubscribeChanges {
            workspace, source, ..
        } => changes::subscribe(shared, workspace, source, subscriber).await?,
        ReviewRequest::SubscribeFiles {
            workspace,
            worktree,
        } => {
            let topic = if let Some(worktree) = worktree {
                workspaces::children::git(shared, workspace, worktree)?;
                feeds::Topic::ChildFiles(workspace, worktree)
            } else {
                workspaces::git(shared, workspace)?;
                feeds::Topic::Files(workspace)
            };
            shared.review.feeds.follow(topic, subscriber);
            ReviewResponse::FilesSubscribed
        }
        ReviewRequest::SubscribeReview { workspace } => {
            comments::subscribe(shared, workspace, subscriber).await?
        }
        ReviewRequest::SubscribeChecks { workspace, want } => {
            forge::subscribe(shared, workspace, subscriber, want).await?
        }
        _ => return Err(Failure::Unsupported),
    };
    Ok(Response::Review(opened))
}

/// Ends `subscription` on `connection` if it is one of review's. Whether
/// it was.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    shared.review.feeds.unsubscribe(connection, subscription)
}

/// Ends every review subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    shared.review.feeds.disconnected(connection);
    forge::disconnected(shared, connection);
}

/// Answers a request only one connection's window can make: the Checks feed's
/// wants and the window's visibility.
///
/// # Errors
///
/// [`Failure::Unsupported`] for another request.
pub(crate) fn connection_request(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    request: &ReviewRequest,
) -> Result<Response, Failure> {
    forge::connection_request(shared, connection, request)
}

/// An app connected: its stale pull requests are refreshed.
pub(crate) fn client_connected(shared: &Arc<Shared>) {
    forge::connected(shared);
}

/// What `project`'s repository was found to support; all unknown until the
/// daemon has asked its host.
pub(crate) fn capabilities(
    shared: &Shared,
    project: ensemblr_core::ProjectId,
) -> ensemblr_core::forge::ForgeCapabilities {
    forge::store::repo(shared, project)
        .map(|repo| repo.capabilities)
        .unwrap_or_default()
}

/// The daemon's state is open: fold every Workspace's review from the log,
/// and start the GitHub monitor.
pub(crate) fn started(shared: &Arc<Shared>) {
    shared.review.records.load(&shared.state.store());
    forge::started(shared);
}

/// The daemon is stopping.
pub(crate) fn stopping(shared: &Shared) {
    forge::stopping(shared);
}

/// `workspace`'s worker saw `batch` and worked its changes out (`stats`,
/// while it is watched): All files and Changes subscribers, relocation,
/// the PR monitor's push trigger, the Checks feed and the sidebar's pull
/// request hear of it, and with moved refs the child worktrees, which may be
/// ahead of and behind the root by other counts, and the Issue links, which go
/// by the `origin`.
pub(crate) fn worktree_changed(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    stats: Option<&Stats>,
    batch: &Batch,
) {
    if batch.entries || batch.rescan {
        shared
            .review
            .feeds
            .put(feeds::Topic::Files(workspace), ReviewUpdate::Files);
    }
    changes::observe(shared, workspace, stats, batch);
    comments::observe(shared, workspace, batch);
    forge::observe(shared, workspace, batch);
    forge::worktree_changed(shared, workspace, batch.refs || batch.rescan);
    if batch.refs {
        crate::integrations::links::refs_moved(shared, workspace);
        workspaces::children::refresh_soon(shared, workspace);
    }
}

/// A Session of `workspace` recorded `entry`. A tool call that runs one
/// of the pull request commands refreshes the pull request when its result
/// arrives. It runs for
/// every entry, so it allocates nothing for anything but a tool call.
pub(crate) fn entry_seen(shared: &Arc<Shared>, workspace: WorkspaceId, entry: &EntryKind) {
    if matches!(
        entry,
        EntryKind::ToolCall { .. } | EntryKind::ToolResult { .. }
    ) {
        forge::tool_call_seen(shared, workspace, entry);
    }
}

/// A terminal of `workspace` sent a line (phase 9 calls this from its PTY
/// input, on `\r`): the same trigger as a tool call.
pub(crate) fn terminal_line(shared: &Arc<Shared>, workspace: WorkspaceId, line: &str) {
    forge::command_seen(shared, workspace, line);
}
