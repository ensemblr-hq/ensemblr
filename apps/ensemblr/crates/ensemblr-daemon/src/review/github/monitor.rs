//! The PR monitor's state and its one timer: each Workspace's pull request
//! as last seen, why the last refresh failed, the backoff, the extra
//! refreshes a push or a command asks for, and the deadline queue the
//! timer sleeps on. A refresh is [`super::refresh`]'s.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use ensemblr_core::review::pr::{self, Carried, PrState, TierFacts};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{GithubThreads, RefreshFailure};
use gix::ObjectId;
use tokio::sync::{Mutex as AsyncMutex, Notify, Semaphore};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use super::queue::Queue;
use super::store::{Repo, Stored};
use crate::shared::Shared;
use crate::state::lock;

/// How many `gh` run at once, daemon-wide.
const GH_AT_ONCE: usize = 2;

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

/// After a `gh pr …` command, ask again this long after it.
pub(super) const AFTER_COMMAND: [Duration; 2] = [Duration::from_secs(10), Duration::from_secs(30)];

/// Why an extra refresh was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Extra {
    /// A push, until a pull request shows.
    Push,
    /// A pull request command, whatever the refresh finds.
    Command,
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

/// What GitHub's side knows of a Project's repository.
#[derive(Debug, Clone)]
pub(super) enum Known {
    /// It is on GitHub.
    Github {
        repo: Repo,
        /// The remote slug used for lookup, if the checkout default was bypassed.
        asked: Option<String>,
    },
    /// It isn't.
    NotGithub,
}

/// One Workspace, as the monitor knows it.
#[derive(Debug, Default)]
pub(super) struct Watched {
    /// Its stored row was read.
    pub(super) loaded: bool,
    /// Its pull request, as the last good refresh saw it.
    pub(super) stored: Stored,
    /// The last mergeability verdict GitHub gave, for an `Unknown`.
    pub(super) carried: Option<Carried>,
    /// The deployment preview's link.
    pub(super) deployment: Option<String>,
    /// Why the last thread read failed.
    pub(super) threads_failure: Option<RefreshFailure>,
    /// Failed refreshes in a row.
    pub(super) failures: u32,
    /// What GitHub asked to wait, after a rate limit.
    pub(super) retry_after: Option<Duration>,
    /// When the branch was last seen pushed.
    pub(super) pushed_at: Option<i64>,
    /// The remote-tracking ref's tip as last read.
    pub(super) remote_ref: RemoteRef,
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
    /// Its checks run, as of `now`.
    pub(super) fn checking(&self, now: i64) -> bool {
        self.stored
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| pr::checking(snapshot, self.stored.checks_seen_at, now))
    }

    /// Its GitHub threads, as the review view shows them.
    pub(super) fn threads(&self) -> GithubThreads {
        GithubThreads {
            threads: self.stored.threads.clone(),
            fetched_at: self.stored.threads_at,
            failure: self.threads_failure,
        }
    }

    /// When it is due again, its tier given what else is known, as of
    /// `instant` and `now`: the tier's interval, doubled per failure up to
    /// ten minutes and never sooner than GitHub asked, then the earliest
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

    /// The tier's facts, as of `now`, with the rest from `github`,
    /// `upstream` and `archived`.
    pub(super) fn tier_facts(
        &self,
        (github, upstream, archived): (bool, bool, bool),
        now: i64,
    ) -> TierFacts {
        TierFacts {
            github,
            upstream,
            archived,
            state: self
                .stored
                .snapshot
                .as_ref()
                .map(|snapshot| snapshot.state.clone()),
            checking: self.checking(now),
            unsettled: self.stored.snapshot.as_ref().is_some_and(pr::unsettled),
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
}

/// The monitor's insides, shared with its timer.
#[derive(Debug)]
pub(in crate::review) struct Inner {
    pub(super) state: Mutex<State>,
    /// Wakes the timer when the earliest deadline moves.
    wake: Notify,
    /// The `gh` that may run at once.
    pub(super) permits: Semaphore,
    /// One refresh per Workspace at a time.
    refreshing: Mutex<HashMap<WorkspaceId, Arc<AsyncMutex<()>>>>,
    /// The timer, once started.
    timer: Mutex<Option<AbortHandle>>,
}

impl Inner {
    /// Nothing known, nothing due.
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(State {
                queue: Queue::new(),
                watched: HashMap::new(),
                repos: HashMap::new(),
            }),
            wake: Notify::new(),
            permits: Semaphore::new(GH_AT_ONCE),
            refreshing: Mutex::default(),
            timer: Mutex::default(),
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

    /// Starts the timer, once.
    pub(super) fn start(self: &Arc<Self>, shared: &Arc<Shared>) {
        let mut timer = lock(&self.timer);
        if timer.is_none() {
            let task = tokio::spawn(run(Arc::downgrade(shared), Arc::clone(self)));
            *timer = Some(task.abort_handle());
        }
    }

    /// Stops the timer.
    pub(super) fn stop(&self) {
        if let Some(timer) = lock(&self.timer).take() {
            timer.abort();
        }
    }
}

/// The timer: sleeps until the earliest deadline, then starts every
/// Workspace due, each waiting for a `gh` permit.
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
            tokio::spawn(async move {
                if let Err(failure) = super::refresh(&shared, workspace, false).await {
                    tracing::debug!(%workspace, %failure, "the pull request's refresh failed");
                }
            });
        }
    }
}
