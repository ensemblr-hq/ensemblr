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
use ensemblr_core::review::pr::PrState;
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    ChecksWant, Failure, GithubThreads, Response, ReviewRequest, ReviewResponse,
};
use gix::ObjectId;
use tokio::sync::OwnedSemaphorePermit;
use tokio::time::Instant;

pub(crate) use actions::{retarget, send};
pub(in crate::review) use fetch::{failure as gh_failure, pr_merge};
pub(crate) use refresh::current;
pub(in crate::review) use refresh::{by_number, forget_repo, refresh, refresh_in, repo};

use crate::git::RequestCommits;
use crate::outbox::{ConnectionId, Subscriber};
use crate::review::feeds::Topic;
use crate::review::merge;
use crate::shared::Shared;
use crate::state::lock;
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
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(monitor::Inner::new()),
        }
    }

    /// A background lane of github.com, which the Backlog's `issue list`
    /// takes too (phase 14), held until the permit drops.
    pub(crate) async fn gh_permit(&self) -> Option<OwnedSemaphorePermit> {
        self.permit(Forge::Github, "github.com", false).await
    }

    /// A lane of `host` for one CLI call, held until the permit drops: with
    /// `waited` one of those kept for a request the user waits on, else a
    /// background one. A GitLab call counts against the host's budget, since
    /// GitLab limits all of a user's requests a minute together.
    pub(crate) async fn permit(
        &self,
        forge: Forge,
        host: &str,
        waited: bool,
    ) -> Option<OwnedSemaphorePermit> {
        let lane = if waited {
            lanes::Lane::Interactive
        } else {
            lanes::Lane::Background
        };
        let permit = self.inner.lanes.lane(forge, host, lane).await;
        if forge == Forge::Gitlab {
            let host = self.inner.lanes.of(forge, host);
            lock(&host.budget).charge(Instant::now());
        }
        permit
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

/// Answers `request` from the daemon's state in `shared` when it is
/// `RefreshPullRequest`, `Push`, `SendAction`, `CompareUrl`, `MarkReady`,
/// `PreviewMerge` or `MergePullRequest` (the last two through `merge`),
/// and returns the answer.
///
/// # Errors
///
/// [`Failure::Unsupported`] for any other request, else what the request's
/// own work fails with.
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
        ReviewRequest::Push { workspace } => push::push(shared, workspace).await?,
        ReviewRequest::SendAction {
            workspace,
            session,
            new_id,
            action,
        } => send(shared, workspace, session, new_id, action, None).await?,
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

/// Answers what only one connection's window can say, `request` being its
/// `SetChecksWant` or `AppVisibility`: the daemon in `shared` keeps it for
/// `connection`, forgets it when that ends, and returns `done`.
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

/// Whether any app's window shows `workspace`, active or not.
pub(crate) fn open_in_an_app(shared: &Shared, workspace: WorkspaceId) -> bool {
    shared.review.forge.inner.is_open(workspace)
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

/// The daemon started: publish each live Workspace's stored pull request, which
/// asks no forge whose it is, schedule each by its tier, and refresh each that
/// has a tier, [`monitor::STARTUP_STAGGER`] apart.
pub(crate) fn started(shared: &Arc<Shared>) {
    shared.review.forge.inner.start(shared);
    let live = live_workspaces(shared);
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let mut staggered = 0_u32;
        for workspace in live {
            refresh::put(&shared, workspace, false).await;
            let inner = &shared.review.forge.inner;
            inner.with(workspace, monitor::Watched::note_tip);
            refresh::schedule_next(&shared, workspace);
            if refresh::has_tier(&shared, workspace) {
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
            refresh::load(&shared, workspace);
            let inner = &shared.review.forge.inner;
            let fetched_at = inner.with(workspace, |watched| watched.stored.fetched_at);
            let old = fetched_at.is_none_or(|at| facts::now() - at > stale);
            if old && refresh::has_tier(&shared, workspace) {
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
    if watched.current().is_none() || watched.settled() {
        for after in monitor::AFTER_PUSH {
            watched.extras.insert(now + after, monitor::Extra::Push);
        }
        return (true, false);
    }
    let Some(pushed) = tip.and_then(|tip| CommitId::from_str(&tip.to_string()).ok()) else {
        return (true, false);
    };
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
/// asked about ([`base_moved`]) and what it declares now is read; that is also
/// done the first time the ref is seen here, as it may have moved before.
pub(crate) fn observe(shared: &Arc<Shared>, workspace: WorkspaceId, batch: &Batch) {
    if !(batch.refs || batch.rescan) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let Ok(facts) = facts::live(&shared, workspace) else {
            return;
        };
        let tip = view::tip(&facts, facts.tracking_ref()).await;
        let base_tip = match facts.base_name() {
            Some(base) => view::tip(&facts, format!("refs/remotes/{}/{base}", facts.remote)).await,
            None => None,
        };
        let now = Instant::now();
        let inner = &shared.review.forge.inner;
        let (base_differs, (poke_now, base_moved_now, awaiting)) =
            inner.with(workspace, |watched| {
                let differs = watched.base_ref != monitor::RemoteRef::Read(base_tip);
                (differs, note_refs(watched, tip, base_tip, now))
            });
        if base_differs {
            crate::automation::fetch::follow_base(&shared, facts.project, false);
        }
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
    let mut state = lock(&inner.state);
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
                && watched.current().is_some_and(|snapshot| {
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

/// `workspace`'s worktree changed: publish its pull request again while its
/// Checks feed is followed, so the PR band's uncommitted, unpushed and
/// conflicting work follows edits, commits and pushes rather than the next
/// refresh. With `refs`, its refs or git configuration may have changed, which
/// can hide a stored pull request, followed or not. One send at a time per
/// Workspace; changes meanwhile fold into one more, [`RESEND_GAP`] later.
pub(crate) fn worktree_changed(shared: &Arc<Shared>, workspace: WorkspaceId, refs: bool) {
    let followed = shared.review.feeds.followed(&Topic::Checks(workspace));
    let inner = &shared.review.forge.inner;
    let start = inner.with(workspace, |watched| {
        let wanted = followed || (refs && watched.stored.snapshot.is_some());
        watched.resend_again |= wanted && watched.resending;
        wanted && !std::mem::replace(&mut watched.resending, true)
    });
    if !start {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        loop {
            refresh::put(&shared, workspace, false).await;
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
            actions::expect_command(shared, workspace);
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
        actions::expect_command(shared, workspace);
    }
}

/// The commits of `workspace`'s pull request for its change stats, as of the
/// last look at its remote.
pub(crate) fn request_commits(shared: &Shared, workspace: WorkspaceId) -> Option<RequestCommits> {
    let inner = &shared.review.forge.inner;
    inner.with(workspace, |watched| watched.commits())
}

/// `workspace` moved onto a successor branch (ADR 0156): once a refresh
/// of the old branch in flight has ended, forget the pull request and the
/// threads it saw, so the pill, the summary and Checks show none until
/// the new branch has its own. The poller asks GitHub by branch, so it
/// never finds the old one again. The repository verified for the remote stays
/// known, so a request can be created at once.
pub(crate) async fn left_branch(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let inner = &shared.review.forge.inner;
    let held = inner.refresh_lock(workspace);
    let _held = held.lock().await;
    let now = facts::now();
    let stored = inner.with(workspace, |watched| {
        *watched = monitor::Watched {
            loaded: true,
            stored: store::Stored {
                verified: watched.stored.verified.take(),
                fetched_at: Some(now),
                threads_at: Some(now),
                ..store::Stored::default()
            },
            last_started: watched.last_started,
            reads: watched.reads,
            ..monitor::Watched::default()
        };
        watched.stored.clone()
    });
    store::save(shared, workspace, &stored);
    refresh::put(shared, workspace, true).await;
}

/// `workspace`'s threads on its forge, as last read; none while its pull
/// request may not be shown. It waits for git at most.
pub(in crate::review) async fn threads(shared: &Shared, workspace: WorkspaceId) -> GithubThreads {
    if let Err(failure) = refresh::look(shared, workspace).await {
        tracing::debug!(%workspace, %failure, "no threads to read");
        return GithubThreads::default();
    }
    let inner = &shared.review.forge.inner;
    inner.with(workspace, |watched| watched.threads())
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
#[cfg(test)]
mod shown_tests;
