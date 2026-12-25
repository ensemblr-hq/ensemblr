//! Builder B: the pull request through the Project's forge CLI. The
//! monitor keeps each Workspace's snapshot (view, checks, threads,
//! deployment) on one coalesced deadline queue for the whole daemon,
//! refreshed at once by the local signals (a push seen as the remote-tracking
//! ref moving, the base branch moving, a pull request command's result, the
//! Checks tab opening, the window regaining focus, our own actions), by the
//! cheap probes between refreshes ([`probe`]), and otherwise only while a
//! tier says so (`ensemblr_core::review::pr::tier`). It links the pull
//! request and records its state changes, puts the pill on the hub
//! (`Hub::put_pr`) and the Checks tab on its feed, and starts the close-out
//! when it sees a merge. Push, the action prompts and the compare link live
//! here too; merging is `merge`'s. GitHub's and GitLab's calls and parsers
//! are `github`'s and `gitlab`'s (ADR 0239, 0241). Plan §2.6, §2.7.

mod actions;
pub(in crate::review) mod facts;
mod fetch;
#[cfg(test)]
pub(in crate::review) mod fixture;
mod github;
mod gitlab;
mod lanes;
mod monitor;
mod probe;
mod push;
mod queue;
mod refresh;
mod signals;
pub(in crate::review) mod store;
mod view;

use std::str::FromStr as _;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::forge::Forge;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{self, PrSnapshot, PrState};
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    ChecksWant, Failure, GithubThreads, Response, ReviewRequest, ReviewResponse,
};
use gix::ObjectId;
use tokio::sync::OwnedSemaphorePermit;
use tokio::time::Instant;

pub(crate) use actions::retarget;
pub(in crate::review) use fetch::{failure as gh_failure, pr_merge};
pub(in crate::review) use refresh::{forget_repo, refresh, refresh_in, repo};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::review::feeds::Topic;
use crate::review::merge;
use crate::shared::Shared;
use crate::watch::Batch;

/// How old a snapshot may be when the Checks tab opens before it is asked
/// for again.
const STALE: Duration = Duration::from_secs(15);

/// The least time between two sends of the Checks view that worktree
/// changes ask for: an agent's edits arrive every 100 ms, and each send
/// counts the uncommitted files again.
const RESEND_GAP: Duration = Duration::from_secs(1);

/// Builder B's PR monitor: the snapshots, the deadline queue and its timers,
/// the backoff after failures, each host's lanes.
#[derive(Debug)]
pub(crate) struct Monitor {
    pub(in crate::review) inner: Arc<monitor::Inner>,
}

impl Monitor {
    /// Nothing scheduled.
    pub(crate) fn new(_config: &Config) -> Self {
        Self {
            inner: Arc::new(monitor::Inner::new()),
        }
    }

    /// A background lane of github.com, which the Backlog's `issue list`
    /// takes too (phase 14), held until the permit drops.
    pub(crate) async fn gh_permit(&self) -> Option<OwnedSemaphorePermit> {
        self.inner
            .lanes
            .lane(Forge::Github, "github.com", lanes::Lane::Background)
            .await
    }
}

/// Has a `request` the user waits on ask `gh` which repository its Workspace's
/// Project is again, whatever an earlier read heard.
fn ask_again(shared: &Shared, request: &ReviewRequest) {
    let (ReviewRequest::RefreshPullRequest { workspace }
    | ReviewRequest::SendAction { workspace, .. }
    | ReviewRequest::CompareUrl { workspace }
    | ReviewRequest::MarkReady { workspace }
    | ReviewRequest::PreviewMerge { workspace }
    | ReviewRequest::MergePullRequest { workspace, .. }) = request
    else {
        return;
    };
    if let Ok(facts) = facts::live(shared, *workspace) {
        shared.review.hosts.lookups.retry(&facts.root);
    }
}

/// Answers `RefreshPullRequest`, `AppFocused`, `Push`, `SendAction`,
/// `CompareUrl`, `MarkReady`, `PreviewMerge` and `MergePullRequest` (the
/// last two through `merge`); anything else is `Unsupported`.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    ask_again(shared, &request);
    let answer = match request {
        ReviewRequest::RefreshPullRequest { workspace } => {
            refresh(shared, workspace, false).await?;
            return Ok(Response::Done);
        }
        ReviewRequest::AppFocused { workspace } => {
            if let Some(workspace) = workspace {
                poke(shared, workspace);
            }
            return Ok(Response::Done);
        }
        ReviewRequest::Push { workspace } => push::push(shared, workspace).await?,
        ReviewRequest::SendAction {
            workspace,
            session,
            new_id,
            action,
        } => actions::send(shared, workspace, session, new_id, action).await?,
        ReviewRequest::CompareUrl { workspace } => actions::compare_url(shared, workspace).await?,
        ReviewRequest::MarkReady { workspace } => {
            return actions::mark_ready(shared, workspace).await;
        }
        ReviewRequest::PreviewMerge { workspace } => ReviewResponse::MergePreview {
            preview: Box::new(merge::preview(shared, workspace).await?),
        },
        ReviewRequest::MergePullRequest {
            workspace,
            method,
            override_checks,
            expected_head,
        } => ReviewResponse::Merged {
            outcome: merge::merge(
                shared,
                workspace,
                method,
                override_checks,
                expected_head,
                ensemblr_core::review::merge::MergeOrigin::Button,
            )
            .await?,
        },
        _ => return Err(Failure::Unsupported),
    };
    Ok(Response::Review(answer))
}

/// Answers what only one connection's window can say: `SetChecksWant`,
/// `AppVisibility` and `AppFocused`, which is `AppVisibility` with the window
/// active. The daemon forgets all of it when `connection` ends.
///
/// # Errors
///
/// [`Failure::Unsupported`] for any other request.
pub(crate) fn connection_request(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    request: &ReviewRequest,
) -> Result<Response, Failure> {
    let inner = &shared.review.forge.inner;
    match *request {
        ReviewRequest::SetChecksWant { workspace, want } => {
            let before = inner.set_want(connection, workspace, want);
            let before = before.unwrap_or_default();
            if (want.threads && !before.threads) || (want.deployment && !before.deployment) {
                poke(shared, workspace);
            }
        }
        ReviewRequest::AppFocused { workspace } => {
            inner.set_shown(connection, workspace, true);
            if let Some(workspace) = workspace {
                poke(shared, workspace);
            }
        }
        ReviewRequest::AppVisibility { workspace, active } => {
            inner.set_shown(connection, workspace, active);
            if let (true, Some(workspace)) = (active, workspace) {
                poke(shared, workspace);
            }
        }
        _ => return Err(Failure::Unsupported),
    }
    Ok(Response::Done)
}

/// `connection` ended: its window and its Checks wants are forgotten.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    shared.review.forge.inner.disconnected(connection);
}

/// Opens a checks subscription: follows `Topic::Checks(workspace)` with what
/// the client `want`s, refreshes a snapshot older than 15 s, and answers
/// `ChecksSubscribed`.
pub(crate) async fn subscribe(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    subscriber: Subscriber,
    want: ChecksWant,
) -> Result<ReviewResponse, Failure> {
    facts::of(shared, workspace)?;
    shared
        .review
        .forge
        .inner
        .set_want(subscriber.connection(), workspace, want);
    shared
        .review
        .feeds
        .follow(Topic::Checks(workspace), subscriber);
    refresh::load(shared, workspace);
    let fetched_at = shared
        .review
        .forge
        .inner
        .with(workspace, |watched| watched.stored.fetched_at);
    let stale = i64::try_from(STALE.as_millis()).unwrap_or(i64::MAX);
    if fetched_at.is_none_or(|at| facts::now() - at > stale) {
        poke(shared, workspace);
    }
    Ok(ReviewResponse::ChecksSubscribed {
        checks: Box::new(view::checks_view(shared, workspace).await),
    })
}

/// The live Workspaces, in no particular order.
fn live_workspaces(shared: &Shared) -> Vec<WorkspaceId> {
    shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .map(|entry| entry.workspace.id)
        .collect()
}

/// The daemon started: read the stored snapshots, put each live
/// Workspace's pill on the hub, schedule each by its tier, and refresh each
/// that has a tier, [`monitor::STARTUP_STAGGER`] apart.
pub(crate) fn started(shared: &Arc<Shared>) {
    shared.review.forge.inner.start(shared);
    let live = live_workspaces(shared);
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let mut staggered = 0_u32;
        for workspace in live {
            let Ok(facts) = facts::live(&shared, workspace) else {
                continue;
            };
            refresh::load(&shared, workspace);
            let tip = view::tracking_tip(&facts).await;
            refresh::note_scope(&shared, &facts, tip.is_some()).await;
            let (pill, number) = shared.review.forge.inner.with(workspace, |watched| {
                watched.remote_ref = monitor::RemoteRef::Read(tip);
                let now = facts::now();
                (
                    pr::pill(
                        watched.stored.snapshot.as_ref(),
                        watched.checking(now),
                        watched.awaiting_head(now).is_some(),
                    ),
                    watched
                        .stored
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.pr.number),
                )
            });
            shared.live.hub.put_pr(workspace, pill, number);
            refresh::schedule_next(&shared, &facts, tip.is_some());
            if refresh::has_tier(&shared, &facts, tip.is_some()) {
                stagger(&shared, workspace, staggered);
                staggered += 1;
            }
        }
    });
}

/// Refreshes `workspace` `place` steps of [`monitor::STARTUP_STAGGER`] from
/// now.
fn stagger(shared: &Shared, workspace: WorkspaceId, place: u32) {
    shared
        .review
        .forge
        .inner
        .schedule(workspace, Instant::now() + monitor::STARTUP_STAGGER * place);
}

/// An app connected: refresh each Workspace with a tier whose snapshot is
/// older than [`monitor::RECONNECT_STALE`], [`monitor::STARTUP_STAGGER`]
/// apart.
pub(crate) fn connected(shared: &Arc<Shared>) {
    let live = live_workspaces(shared);
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let stale = i64::try_from(monitor::RECONNECT_STALE.as_millis()).unwrap_or(i64::MAX);
        let mut staggered = 0_u32;
        for workspace in live {
            let Ok(facts) = facts::live(&shared, workspace) else {
                continue;
            };
            refresh::load(&shared, workspace);
            let (fetched_at, upstream) = shared.review.forge.inner.with(workspace, |watched| {
                (
                    watched.stored.fetched_at,
                    watched.scope.as_ref().is_some_and(|scope| scope.upstream),
                )
            });
            let old = fetched_at.is_none_or(|at| facts::now() - at > stale);
            if old && refresh::has_tier(&shared, &facts, upstream) {
                stagger(&shared, workspace, staggered);
                staggered += 1;
            }
        }
    });
}

/// The daemon is stopping: the timers stop.
pub(crate) fn stopping(shared: &Shared) {
    shared.review.forge.inner.stop();
}

/// What a worker batch's new remote-tracking tips mean for `watched`, and the retries it queues.
///
/// `tip` is the branch's tip and `base_tip` its base's, as just read; `now` is the instant the retries count from.
///
/// Returns whether to poke the Workspace, whether the base moved, and whether an open pull request now awaits the pushed head.
fn note_refs(
    watched: &mut monitor::Watched,
    tip: Option<ObjectId>,
    base_tip: Option<ObjectId>,
    now: Instant,
) -> (bool, bool, bool) {
    let base_moved_now =
        match std::mem::replace(&mut watched.base_ref, monitor::RemoteRef::Read(base_tip)) {
            monitor::RemoteRef::Read(before) => before != base_tip && base_tip.is_some(),
            monitor::RemoteRef::Unread => false,
        };
    let previous = std::mem::replace(&mut watched.remote_ref, monitor::RemoteRef::Read(tip));
    let (poke_now, awaiting) = match previous {
        monitor::RemoteRef::Read(before) if before != tip && tip.is_some() => {
            note_push(watched, tip, now)
        }
        monitor::RemoteRef::Read(_) => (false, false),
        monitor::RemoteRef::Unread => (tip.is_some(), false),
    };
    (poke_now, base_moved_now, awaiting)
}

/// Records that `watched`'s branch was pushed to `tip` and queues the retries it needs.
///
/// `now` is the instant the retries count from.
///
/// Returns whether to poke the Workspace and whether an open pull request now awaits the pushed head.
fn note_push(watched: &mut monitor::Watched, tip: Option<ObjectId>, now: Instant) -> (bool, bool) {
    watched.pushed_at = Some(facts::now());
    let open = watched
        .stored
        .snapshot
        .as_ref()
        .is_some_and(|snapshot| matches!(snapshot.state, PrState::Open | PrState::Draft));
    if watched.stored.snapshot.is_none() || watched.settled() {
        for after in monitor::AFTER_PUSH {
            watched.extras.insert(now + after, monitor::Extra::Push);
        }
        return (true, false);
    }
    let Some(pushed) = tip.and_then(|tip| CommitId::from_str(&tip.to_string()).ok()) else {
        return (true, false);
    };
    if !open {
        return (true, false);
    }
    watched.awaiting = Some(monitor::Awaiting {
        pushed,
        at: facts::now(),
    });
    for after in monitor::AFTER_PUSH_OPEN {
        watched.extras.insert(now + after, monitor::Extra::PushOpen);
    }
    (false, true)
}

/// `workspace`'s worker saw `batch`: when its branch's remote-tracking ref
/// moved (a push from anywhere), refresh, and keep retrying at +10 s, +30 s
/// and +60 s while no pull request shows; to an open pull request, mark the
/// pushed head as awaited and refresh at [`monitor::AFTER_PUSH_OPEN`]. When
/// the base branch's remote-tracking ref moved, its open pull requests are
/// asked about ([`base_moved`]).
pub(crate) fn observe(shared: &Arc<Shared>, workspace: WorkspaceId, batch: &Batch) {
    if !(batch.refs || batch.rescan) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let Ok(facts) = facts::live(&shared, workspace) else {
            return;
        };
        let tip = view::tracking_tip(&facts).await;
        let base_tip = view::base_tip(&facts).await;
        let now = Instant::now();
        let inner = &shared.review.forge.inner;
        let (poke_now, base_moved_now, awaiting) =
            inner.with(workspace, |watched| note_refs(watched, tip, base_tip, now));
        if awaiting {
            inner.schedule(workspace, now + monitor::AFTER_PUSH_OPEN[0]);
            refresh::put(&shared, workspace, false).await;
        }
        if poke_now {
            inner.poke(workspace);
        }
        if base_moved_now && let Some(base) = facts.base_name() {
            base_moved(&shared, facts.project, &base);
        }
    });
}

/// `project`'s `base` branch moved on the remote, seen as its
/// remote-tracking ref moving or as a probe seeing a pull request merge into
/// it: every open pull request into it is asked about at once and again at
/// [`monitor::AFTER_BASE_MOVE`], while the forge works out mergeability
/// again.
pub(crate) fn base_moved(shared: &Shared, project: ProjectId, base: &str) {
    let inner = &shared.review.forge.inner;
    let mut state = crate::state::lock(&inner.state);
    let now = Instant::now();
    let key = (project, base.to_owned());
    if state
        .base_moves
        .get(&key)
        .is_some_and(|last| now.saturating_duration_since(*last) < monitor::DEDUPE)
    {
        return;
    }
    state.base_moves.insert(key, now);
    let targets: Vec<WorkspaceId> = state
        .watched
        .iter()
        .filter(|(_, watched)| {
            watched
                .scope
                .as_ref()
                .is_some_and(|scope| scope.project == project)
                && watched.stored.snapshot.as_ref().is_some_and(|snapshot| {
                    matches!(snapshot.state, PrState::Open | PrState::Draft)
                        && snapshot.pr.base.as_str() == base
                })
        })
        .map(|(workspace, _)| *workspace)
        .collect();
    drop(state);
    for workspace in targets {
        inner.poke(workspace);
        inner.poke_and_follow(workspace, monitor::Extra::Base, &monitor::AFTER_BASE_MOVE);
    }
}

/// `workspace`'s worktree changed: while its Checks feed is followed, send
/// the view again, so the PR band's uncommitted, unpushed and conflicting
/// work follows edits, commits and pushes rather than the next GitHub
/// refresh. One send at a time per Workspace; changes that come meanwhile
/// fold into one more, [`RESEND_GAP`] later.
pub(crate) fn worktree_changed(shared: &Arc<Shared>, workspace: WorkspaceId) {
    if !shared.review.feeds.followed(&Topic::Checks(workspace)) {
        return;
    }
    let inner = &shared.review.forge.inner;
    let start = inner.with(workspace, |watched| {
        if watched.resending {
            watched.resend_again = true;
        }
        !std::mem::replace(&mut watched.resending, true)
    });
    if !start {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        loop {
            view::put_checks(&shared, workspace).await;
            let again = shared.review.forge.inner.with(workspace, |watched| {
                let again = std::mem::take(&mut watched.resend_again);
                watched.resending = again;
                again
            });
            if !again {
                return;
            }
            tokio::time::sleep(RESEND_GAP).await;
        }
    });
}

/// Refresh `workspace` now (deduplicated within 2 s).
pub(crate) fn poke(shared: &Arc<Shared>, workspace: WorkspaceId) {
    shared.review.forge.inner.poke(workspace);
}

/// A Session of `workspace` recorded `entry`. A tool call that changes a
/// pull request (a `gh` or `glab` command, the forge's API with a write
/// method, or an MCP tool that says so) is remembered, and its result,
/// which comes after the call ends, refreshes the pull request at
/// [`monitor::AFTER_COMMAND`].
pub(crate) fn tool_call_seen(shared: &Arc<Shared>, workspace: WorkspaceId, entry: &EntryKind) {
    let inner = &shared.review.forge.inner;
    match entry {
        EntryKind::ToolCall { call, tool, input }
            if signals::tool_changes_pull_request(tool, input) =>
        {
            inner.expect_result(workspace, call);
        }
        EntryKind::ToolResult { call, .. } if inner.take_result(workspace, call) => {
            command(shared, workspace);
        }
        _ => {}
    }
}

/// A command line of `workspace`'s (a terminal's): one that changes a pull
/// request refreshes it at [`monitor::AFTER_COMMAND`], counted from the line
/// being sent, since a terminal says when a line ends no more than a shell
/// does.
pub(crate) fn command_seen(shared: &Arc<Shared>, workspace: WorkspaceId, line: &str) {
    if signals::changes_pull_request(line) {
        command(shared, workspace);
    }
}

/// A pull request command ran: ask again soon after.
fn command(shared: &Arc<Shared>, workspace: WorkspaceId) {
    actions::expect_command(shared, workspace);
}

/// The pull request `workspace` saw last, as stored: Continue reads that
/// it merged, and at which head (ADR 0156).
pub(crate) fn last_pr(shared: &Shared, workspace: WorkspaceId) -> Option<PrSnapshot> {
    refresh::load(shared, workspace);
    shared
        .review
        .forge
        .inner
        .with(workspace, |watched| watched.stored.snapshot.clone())
}

/// `workspace` moved onto a successor branch (ADR 0156): once a refresh
/// of the old branch in flight has ended, forget the pull request and the
/// threads it saw, so the pill, the summary and Checks show none until
/// the new branch has its own. The poller asks GitHub by branch, so it
/// never finds the old one again.
pub(crate) async fn left_branch(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let inner = &shared.review.forge.inner;
    let held = inner.refresh_lock(workspace);
    let _held = held.lock().await;
    let now = facts::now();
    let stored = store::Stored {
        fetched_at: Some(now),
        threads_at: Some(now),
        ..store::Stored::default()
    };
    inner.with(workspace, |watched| {
        *watched = monitor::Watched {
            loaded: true,
            stored: stored.clone(),
            last_started: watched.last_started,
            ..monitor::Watched::default()
        };
    });
    store::save(shared, workspace, &stored);
    refresh::put(shared, workspace, true).await;
}

/// `workspace`'s GitHub threads, as last read.
pub(in crate::review) fn threads(shared: &Shared, workspace: WorkspaceId) -> GithubThreads {
    refresh::load(shared, workspace);
    shared
        .review
        .forge
        .inner
        .with(workspace, |watched| watched.threads())
}

#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod lookup_tests;
#[cfg(test)]
mod ownership_tests;
#[cfg(test)]
mod probe_plan_tests;
#[cfg(test)]
mod schedule_tests;
