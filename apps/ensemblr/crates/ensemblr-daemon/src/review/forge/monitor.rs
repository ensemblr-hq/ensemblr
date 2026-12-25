//! The PR monitor's state and its timers: each Workspace's pull request as
//! last seen, why the last refresh failed, the backoff, the extra
//! refreshes a push, a base move or a command asks for, the deadline queue
//! the refresh timer sleeps on, and what the probes between refreshes know
//! (ADR 0241). A refresh is [`super::refresh`]'s; a probe is
//! [`super::probe`]'s.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use ensemblr_core::forge::{ForgeRepo, ForgeSetting};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{self, Carried, PrState, TierFacts};
use ensemblr_core::{BranchName, ProjectId, WorkspaceId};
use ensemblr_protocol::{ChecksWant, GithubThreads, RefreshFailure};
use gix::ObjectId;
use tokio::sync::{Mutex as AsyncMutex, Notify};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use super::lanes::{Lane, Lanes};
use super::queue::Queue;
use super::store::{Repo, Stored};
use crate::outbox::ConnectionId;
use crate::shared::Shared;
use crate::state::lock;

/// How often a Project's pull requests are probed while any of its
/// Workspaces is live.
pub(super) const REPO_PROBE: Duration = Duration::from_secs(15);

/// How often the head commit's checks are probed while they run, or while
/// the forge still shows the head from before a push.
pub(super) const CHECKS_PROBE: Duration = Duration::from_secs(10);

/// How often the Workspace an active window shows is probed.
pub(super) const SHOWN_PROBE: Duration = Duration::from_secs(5);

/// How often the probe timer looks for a probe that is due.
pub(super) const PROBE_TICK: Duration = Duration::from_secs(1);

/// The probes the daemon allows itself on GitHub, a minute.
pub(super) const GITHUB_PROBES_PER_MIN: u32 = 300;

/// The requests the daemon allows itself on one GitLab host, a minute.
pub(super) const GITLAB_REQUESTS_PER_MIN: u32 = 120;

/// How far apart the refreshes at start, and of a new connection's stale
/// Workspaces, are.
pub(super) const STARTUP_STAGGER: Duration = Duration::from_millis(400);

/// A snapshot older than this is refreshed when an app connects.
pub(super) const RECONNECT_STALE: Duration = Duration::from_secs(60);

/// Pokes within this of a refresh's start wait for its end.
pub(super) const DEDUPE: Duration = Duration::from_secs(2);

/// The longest a failing Workspace waits.
const BACKOFF_MAX: Duration = Duration::from_mins(10);

/// After a push with no pull request yet, ask again this long after it.
pub(super) const AFTER_PUSH: [Duration; 3] = [
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

/// After a push to a branch whose pull request is open, ask again this long
/// after it.
pub(super) const AFTER_PUSH_OPEN: [Duration; 4] = [
    Duration::from_secs(3),
    Duration::from_secs(8),
    Duration::from_secs(15),
    Duration::from_secs(30),
];

/// After the base branch moved, ask again this long after it, while the
/// forge works out mergeability again.
pub(super) const AFTER_BASE_MOVE: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
];

/// After a pull request command's call ended, ask again this long after it.
pub(super) const AFTER_COMMAND: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

/// How many command calls the monitor remembers while their results are
/// awaited.
const PENDING_CALLS_MAX: usize = 256;

/// Why an extra refresh was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Extra {
    /// A push, until a pull request shows.
    Push,
    /// A pull request command, whatever the refresh finds.
    Command,
    /// A push to an open pull request, until the forge reports the head.
    PushOpen,
    /// The base branch moved.
    Base,
}

/// A branch's remote-tracking ref, as the monitor last read it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum RemoteRef {
    /// Not read yet.
    #[default]
    Unread,
    /// Its tip; `None` when there is no such ref.
    Read(Option<ObjectId>),
}

/// What the forge's side knows of a Project's repository.
#[derive(Debug, Clone)]
pub(super) enum Known {
    /// It is on a forge.
    Forge {
        repo: Repo,
        /// The remote's address's repository used for the lookup.
        asked: Option<ForgeRepo>,
        /// The remote's raw address when no repository was asked for, so a
        /// changed alias is looked up again; `None` otherwise.
        source: Option<String>,
    },
}

/// Why one Workspace's forge lookups are suspended: the `git.forge` setting
/// and the remote's raw address the lookup failed under. It stops applying
/// when either changes, and it never leaves the Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Negative {
    /// The setting the lookup ran under.
    pub(super) setting: ForgeSetting,
    /// The remote's raw address; `None` when it has no remote.
    pub(super) remote: Option<String>,
}

/// A head the branch was pushed to while the forge still shows another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Awaiting {
    /// The pushed head.
    pub(super) pushed: CommitId,
    /// When it was pushed, in milliseconds since the Unix epoch.
    pub(super) at: i64,
}

/// What a Workspace's probes need to know without asking git or the
/// store again.
#[derive(Debug, Clone)]
pub(super) struct Scope {
    /// Its Project.
    pub(super) project: ProjectId,
    /// Its branch.
    pub(super) branch: BranchName,
    /// Its repository, from the remote's address; `None` when the Project
    /// has no forge.
    pub(super) forge: Option<ForgeRepo>,
    /// Its branch has an upstream.
    pub(super) upstream: bool,
    /// It is archived.
    pub(super) archived: bool,
}

/// One Workspace's probes: when each last ran and the `ETag` each last
/// answered.
#[derive(Debug, Default)]
pub(super) struct WatchProbe {
    /// The conditional probes' `ETag`, by request path.
    pub(super) etags: HashMap<String, String>,
    /// The last pull-detail revision poked, independent of check revisions.
    pub(super) pull_poked: Option<String>,
    /// When a probe of this Workspace last started.
    pub(super) at: Option<Instant>,
    /// What a probe poked for last: a probe answers the same thing again
    /// only when something else changed.
    pub(super) poked: Option<String>,
    /// A probe of this Workspace runs.
    pub(super) in_flight: bool,
}

/// One Project's repository probe.
#[derive(Debug, Default)]
pub(super) struct ProjectProbe {
    /// Newest server update returned by GitLab, as Unix seconds, for its overlap window.
    pub(super) last_successful: Option<i64>,
    /// The pull request list's `ETag`.
    pub(super) etag: Option<String>,
    /// When the probe last started.
    pub(super) at: Option<Instant>,
    /// A probe of this Project runs.
    pub(super) in_flight: bool,
    /// The numbers of the pull requests seen merged, so a new one says the
    /// base moved.
    pub(super) merged: Option<HashSet<u64>>,
    /// Which Workspace was poked for which version of its pull request.
    pub(super) poked: HashMap<(WorkspaceId, u64), String>,
}

/// A file's modification time and length, enough to see it was rewritten.
pub(super) type ConfigStamp = (std::time::SystemTime, u64);

/// A remote's raw address as last read from git, kept so building the Checks
/// view needn't start git each time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RemoteCache {
    /// The remote's name, which the cache is only good for.
    pub(super) name: String,
    /// The shared git `config` as it was when the address was read: a
    /// changed stamp (the watcher doesn't see that file) drops the cache.
    pub(super) config: Option<ConfigStamp>,
    /// Its address; `None` when the checkout has no such remote.
    pub(super) url: Option<String>,
}

/// One Workspace, as the monitor knows it.
#[derive(Debug, Default)]
pub(super) struct Watched {
    /// Its selected remote's address as last read, until the watcher or a
    /// setting change drops it.
    pub(super) remote_cache: Option<RemoteCache>,
    /// Its stored row was read.
    pub(super) loaded: bool,
    /// Its pull request, as the last good refresh saw it.
    pub(super) stored: Stored,
    /// The settings and remote under which its last lookup found no forge.
    pub(super) negative: Option<Negative>,
    /// Its remote's raw address as last noted.
    pub(super) remote_url: Option<String>,
    /// The last mergeability verdict the forge gave, for an `Unknown`.
    pub(super) carried: Option<Carried>,
    /// The deployment preview's link.
    pub(super) deployment: Option<String>,
    /// Why the last thread read failed.
    pub(super) threads_failure: Option<RefreshFailure>,
    /// Failed refreshes in a row.
    pub(super) failures: u32,
    /// What the forge asked to wait, after a rate limit.
    pub(super) retry_after: Option<Duration>,
    /// When the branch was last seen pushed.
    pub(super) pushed_at: Option<i64>,
    /// The head just pushed to an open pull request, until the forge
    /// reports it.
    pub(super) awaiting: Option<Awaiting>,
    /// The remote-tracking ref's tip as last read.
    pub(super) remote_ref: RemoteRef,
    /// The Base branch's remote-tracking ref's tip as last read.
    pub(super) base_ref: RemoteRef,
    /// Where its probes look.
    pub(super) scope: Option<Scope>,
    /// What its probes last saw.
    pub(super) probe: WatchProbe,
    /// Extra refreshes asked for.
    pub(super) extras: BTreeMap<Instant, Extra>,
    /// When the last refresh started.
    pub(super) last_started: Option<Instant>,
    /// The Checks view is being sent again after a worktree change.
    pub(super) resending: bool,
    /// Another worktree change came while it was.
    pub(super) resend_again: bool,
}

impl Watched {
    /// The head pushed and not yet reported, as of `now` (ms since the
    /// epoch): the forge shows another and [`pr::CHECKS_EXPECTED_MS`] hasn't
    /// passed.
    pub(super) fn awaiting_head(&self, now: i64) -> Option<CommitId> {
        let awaiting = self
            .awaiting
            .filter(|held| now - held.at <= pr::CHECKS_EXPECTED_MS)?;
        self.stored
            .snapshot
            .as_ref()
            .filter(|snapshot| pr::awaiting_push(snapshot, Some(awaiting.pushed)))
            .map(|_| awaiting.pushed)
    }

    /// Its checks run, as of `now`.
    pub(super) fn checking(&self, now: i64) -> bool {
        self.stored.snapshot.as_ref().is_some_and(|snapshot| {
            pr::checking(
                snapshot,
                self.stored.checks_seen_at,
                self.awaiting_head(now).is_some(),
                now,
            )
        })
    }

    /// Its threads on the forge, as the review view shows them.
    pub(super) fn threads(&self) -> GithubThreads {
        GithubThreads {
            threads: self.stored.threads.clone(),
            fetched_at: self.stored.threads_at,
            failure: self.threads_failure.clone(),
        }
    }

    /// When it is due again, its tier given what else is known, as of
    /// `instant` and `now`: the tier's interval, doubled per failure up to
    /// ten minutes and never sooner than the forge asked, then the earliest
    /// extra still ahead.
    pub(super) fn next(
        &self,
        facts: &TierFacts,
        queue: &Queue,
        instant: Instant,
    ) -> Option<Instant> {
        let tiered = pr::tier(facts).map(|interval| {
            let wait = if self.failures == 0 {
                interval
            } else {
                let doubled = interval.saturating_mul(1 << self.failures.min(8));
                doubled
                    .min(BACKOFF_MAX)
                    .max(self.retry_after.unwrap_or_default())
            };
            queue.round(instant + wait)
        });
        let extra = self.extras.range(instant..).next().map(|(at, _)| *at);
        match (tiered, extra) {
            (Some(tiered), Some(extra)) => Some(tiered.min(extra)),
            (tiered, extra) => tiered.or(extra),
        }
    }

    /// The tier's facts, as of `now`, with the rest from `forge`,
    /// `upstream` and `archived`.
    pub(super) fn tier_facts(
        &self,
        (forge, upstream, archived): (bool, bool, bool),
        now: i64,
    ) -> TierFacts {
        TierFacts {
            forge,
            upstream,
            archived,
            state: self
                .stored
                .snapshot
                .as_ref()
                .map(|snapshot| snapshot.state.clone()),
            checking: self.checking(now),
            unsettled: self.stored.snapshot.as_ref().is_some_and(pr::unsettled),
            awaiting_head: self.awaiting_head(now).is_some(),
            pushed_at: self.pushed_at,
            now,
        }
    }

    /// Whether its pull request is closed or merged.
    pub(super) fn settled(&self) -> bool {
        matches!(
            self.stored
                .snapshot
                .as_ref()
                .map(|snapshot| &snapshot.state),
            Some(PrState::Merged { .. } | PrState::Closed)
        )
    }
}

/// What the monitor holds behind one lock.
#[derive(Debug)]
pub(super) struct State {
    /// The deadlines.
    pub(super) queue: Queue,
    /// Each Workspace it knows.
    pub(super) watched: HashMap<WorkspaceId, Watched>,
    /// Each Project's repository, once asked.
    pub(super) repos: HashMap<ProjectId, Known>,
    /// Last base-move signal per Project and base, for watcher deduplication.
    pub(super) base_moves: HashMap<(ProjectId, String), Instant>,
    /// Each Project's repository probe.
    pub(super) projects: HashMap<ProjectId, ProjectProbe>,
}

/// What an app's window shows.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Shown {
    /// The Workspace in front.
    pub(super) workspace: Option<WorkspaceId>,
    /// The window is active.
    pub(super) active: bool,
}

/// The monitor's insides, shared with its timers.
#[derive(Debug)]
pub(in crate::review) struct Inner {
    pub(super) state: Mutex<State>,
    /// Wakes the timer when the earliest deadline moves.
    wake: Notify,
    /// Each host's lanes and probe budget.
    pub(super) lanes: Lanes,
    /// One refresh per Workspace at a time.
    refreshing: Mutex<HashMap<WorkspaceId, Arc<AsyncMutex<()>>>>,
    /// What each connection's window shows.
    shown: Mutex<HashMap<ConnectionId, Shown>>,
    /// What each connection's Checks feed wants.
    wants: Mutex<HashMap<(ConnectionId, WorkspaceId), ChecksWant>>,
    /// The pull request command calls whose results are awaited.
    calls: Mutex<HashSet<(WorkspaceId, String)>>,
    /// The timers, once started.
    timers: Mutex<Vec<AbortHandle>>,
}

impl Inner {
    /// Nothing known, nothing due.
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(State {
                queue: Queue::new(),
                watched: HashMap::new(),
                repos: HashMap::new(),
                projects: HashMap::new(),
                base_moves: HashMap::new(),
            }),
            wake: Notify::new(),
            lanes: Lanes::default(),
            refreshing: Mutex::default(),
            shown: Mutex::default(),
            wants: Mutex::default(),
            calls: Mutex::default(),
            timers: Mutex::default(),
        }
    }

    /// What `read` makes of `workspace`, known or not.
    pub(super) fn with<T>(
        &self,
        workspace: WorkspaceId,
        read: impl FnOnce(&mut Watched) -> T,
    ) -> T {
        let mut state = lock(&self.state);
        read(state.watched.entry(workspace).or_default())
    }

    /// `workspace`'s refresh lock.
    pub(super) fn refresh_lock(&self, workspace: WorkspaceId) -> Arc<AsyncMutex<()>> {
        Arc::clone(lock(&self.refreshing).entry(workspace).or_default())
    }

    /// `workspace` is due at `at` unless sooner already.
    pub(super) fn schedule(&self, workspace: WorkspaceId, at: Instant) {
        let moved = lock(&self.state).queue.schedule(workspace, at);
        if moved {
            self.wake.notify_one();
        }
    }

    /// Refresh `workspace` now, or as soon as the one that just started
    /// ends.
    pub(super) fn poke(&self, workspace: WorkspaceId) {
        let now = Instant::now();
        let at = self.with(workspace, |watched| {
            watched
                .last_started
                .map_or(now, |started| (started + DEDUPE).max(now))
        });
        self.schedule(workspace, at);
    }

    /// Refresh `workspace` after the first of `afters` from now, and keep the
    /// rest as extras, `extra` saying why.
    pub(super) fn poke_and_follow(
        &self,
        workspace: WorkspaceId,
        extra: Extra,
        afters: &[Duration],
    ) {
        let now = Instant::now();
        self.with(workspace, |watched| {
            for after in afters {
                watched.extras.insert(now + *after, extra);
            }
        });
        if let Some(first) = afters.first() {
            self.schedule(workspace, now + *first);
        }
    }

    /// The lane a refresh of `workspace` takes when the caller says none:
    /// the interactive one for the Workspace an active window shows.
    pub(super) fn lane_for(&self, workspace: WorkspaceId) -> Lane {
        if self.is_shown(workspace) {
            Lane::Interactive
        } else {
            Lane::Background
        }
    }

    /// Which Workspace `connection`'s window shows, and whether it is
    /// active.
    pub(super) fn set_shown(
        &self,
        connection: ConnectionId,
        workspace: Option<WorkspaceId>,
        active: bool,
    ) {
        lock(&self.shown).insert(connection, Shown { workspace, active });
    }

    /// Whether an active window shows `workspace`.
    pub(super) fn is_shown(&self, workspace: WorkspaceId) -> bool {
        lock(&self.shown)
            .values()
            .any(|shown| shown.active && shown.workspace == Some(workspace))
    }

    /// The Workspaces active windows show.
    pub(super) fn shown_workspaces(&self) -> HashSet<WorkspaceId> {
        lock(&self.shown)
            .values()
            .filter(|shown| shown.active)
            .filter_map(|shown| shown.workspace)
            .collect()
    }

    /// `connection`'s Checks feed of `workspace` wants `want`; what it wanted
    /// before, if it said.
    pub(super) fn set_want(
        &self,
        connection: ConnectionId,
        workspace: WorkspaceId,
        want: ChecksWant,
    ) -> Option<ChecksWant> {
        lock(&self.wants).insert((connection, workspace), want)
    }

    /// What the followers (`connections`) of `workspace`'s Checks feed want,
    /// together: a follower that said nothing wants everything, and nobody
    /// following wants nothing.
    pub(super) fn want(&self, workspace: WorkspaceId, connections: &[ConnectionId]) -> ChecksWant {
        let wants = lock(&self.wants);
        connections
            .iter()
            .fold(ChecksWant::BAND_ONLY, |sum, connection| {
                let want = wants
                    .get(&(*connection, workspace))
                    .copied()
                    .unwrap_or_default();
                ChecksWant {
                    threads: sum.threads || want.threads,
                    deployment: sum.deployment || want.deployment,
                }
            })
    }

    /// `connection` is gone: its window and its wants with it.
    pub(super) fn disconnected(&self, connection: ConnectionId) {
        lock(&self.shown).remove(&connection);
        lock(&self.wants).retain(|(held, _), _| *held != connection);
    }

    /// A pull request command's call `call` of `workspace` started: its
    /// result will say when to ask.
    pub(super) fn expect_result(&self, workspace: WorkspaceId, call: &str) {
        let mut calls = lock(&self.calls);
        if calls.len() < PENDING_CALLS_MAX {
            calls.insert((workspace, call.to_owned()));
        }
    }

    /// Whether `call` of `workspace` was a pull request command awaiting its
    /// result, which is now here.
    pub(super) fn take_result(&self, workspace: WorkspaceId, call: &str) -> bool {
        lock(&self.calls).remove(&(workspace, call.to_owned()))
    }

    /// Starts the timers, once: the refresh timer and the probe timer.
    pub(super) fn start(self: &Arc<Self>, shared: &Arc<Shared>) {
        let mut timers = lock(&self.timers);
        if timers.is_empty() {
            let refresh = tokio::spawn(run(Arc::downgrade(shared), Arc::clone(self)));
            let probe = tokio::spawn(super::probe::run(Arc::downgrade(shared), Arc::clone(self)));
            timers.extend([refresh.abort_handle(), probe.abort_handle()]);
        }
    }

    /// Stops the timers.
    pub(super) fn stop(&self) {
        for timer in lock(&self.timers).drain(..) {
            timer.abort();
        }
    }
}

/// The timer: sleeps until the earliest deadline, then starts every
/// Workspace due, each waiting for a lane of its host per call.
async fn run(shared: Weak<Shared>, inner: Arc<Inner>) {
    loop {
        let next = lock(&inner.state).queue.next();
        match next {
            None => inner.wake.notified().await,
            Some(at) if at > Instant::now() => {
                tokio::select! {
                    () = tokio::time::sleep_until(at) => {}
                    () = inner.wake.notified() => continue,
                }
            }
            Some(_) => {}
        }
        let due = lock(&inner.state).queue.pop_due(Instant::now());
        let Some(shared) = shared.upgrade() else {
            return;
        };
        for workspace in due {
            let shared = Arc::clone(&shared);
            shared.tasks.clone().spawn(async move {
                let lane = shared.review.forge.inner.lane_for(workspace);
                if let Err(failure) = super::refresh_in(&shared, workspace, false, lane).await {
                    tracing::debug!(%workspace, %failure, "the pull request's refresh failed");
                }
            });
        }
    }
}
