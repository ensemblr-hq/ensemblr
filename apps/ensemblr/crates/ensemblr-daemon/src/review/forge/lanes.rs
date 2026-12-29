//! Each forge host's lanes and request budget (ADR 0241). A host has
//! [`BACKGROUND_LANES`] lanes for timers and probes and [`INTERACTIVE_LANES`]
//! for what the user waits on: the Workspace on screen, the Refresh button,
//! the merge flow and Mark ready. A lane is held for one CLI call, never a
//! refresh, so a hung background call can't delay an interactive one. The
//! probes also draw on the host's budget of requests a minute, which
//! stretches their intervals, and stop while the forge's remaining rate
//! limit is under [`RATE_FLOOR_PERCENT`]. On GitLab the Issues view's calls
//! draw on it too.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_core::forge::Forge;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

use super::monitor::{GITHUB_PROBES_PER_MIN, GITLAB_REQUESTS_PER_MIN};
use crate::forge::api::RateHeaders;
use crate::state::lock;

/// How many calls a host runs at once for timers and probes.
pub(super) const BACKGROUND_LANES: usize = 4;

/// How many calls a host runs at once for what the user waits on.
pub(super) const INTERACTIVE_LANES: usize = 2;

/// Probes pause while the forge's remaining requests are under this share
/// of its limit, until its window resets.
pub(super) const RATE_FLOOR_PERCENT: u32 = 10;

/// How long probes pause when the forge limited the rate and said nothing
/// of when to come back.
const LIMITED_PAUSE: Duration = Duration::from_mins(1);

/// How far back the budget counts requests.
const WINDOW: Duration = Duration::from_mins(1);

/// Which lanes a call takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::review) enum Lane {
    /// Timers, probes and refreshes of Workspaces nobody looks at.
    Background,
    /// What the user waits on.
    Interactive,
}

/// A host's probe budget.
#[derive(Debug)]
pub(super) struct Budget {
    /// The requests a minute the daemon allows itself.
    per_minute: u32,
    /// When each counted request of the last minute was made.
    window: VecDeque<Instant>,
    /// Probes pause until then.
    paused_until: Option<Instant>,
}

impl Budget {
    /// A budget of `per_minute` requests.
    pub(super) const fn new(per_minute: u32) -> Self {
        Self {
            per_minute,
            window: VecDeque::new(),
            paused_until: None,
        }
    }

    /// Forgets the requests made more than a [`WINDOW`] before `now`.
    fn forget_old(&mut self, now: Instant) {
        while self
            .window
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) >= WINDOW)
        {
            self.window.pop_front();
        }
    }

    /// Counts a request made at `now` that isn't a probe. It is never held
    /// back: the probes stretch around it.
    pub(super) fn charge(&mut self, now: Instant) {
        self.forget_old(now);
        self.window.push_back(now);
    }

    /// Whether `requests` more may be made at `now`, which they then count
    /// as having been. A probe that isn't admitted waits for the next tick,
    /// so intervals stretch to fit the budget.
    pub(super) fn admit(&mut self, now: Instant, requests: u32) -> bool {
        if self.paused_until.is_some_and(|until| now < until) {
            return false;
        }
        self.forget_old(now);
        let used = u32::try_from(self.window.len()).unwrap_or(u32::MAX);
        if used.saturating_add(requests) > self.per_minute {
            return false;
        }
        self.window
            .extend(std::iter::repeat_n(now, requests as usize));
        true
    }

    /// What an answer's rate-limit headers say: probes pause until the
    /// window resets once the remaining requests are under the floor, or for
    /// `Retry-After` after a limit. `epoch_s` is now, as Unix seconds.
    pub(super) fn note(&mut self, rate: &RateHeaders, limited: bool, now: Instant, epoch_s: i64) {
        let reset = rate
            .reset_at_s
            .map(|at| Duration::from_secs(u64::try_from(at.saturating_sub(epoch_s)).unwrap_or(0)));
        let under_floor = matches!(
            (rate.limit, rate.remaining),
            (Some(limit), Some(remaining))
                if limit > 0 && u64::from(remaining) * 100 < u64::from(limit) * u64::from(RATE_FLOOR_PERCENT)
        );
        let pause = if limited {
            Some(
                rate.retry_after_s
                    .map(|seconds| Duration::from_secs(u64::from(seconds)))
                    .or(reset)
                    .unwrap_or(LIMITED_PAUSE),
            )
        } else if under_floor {
            Some(reset.unwrap_or(LIMITED_PAUSE))
        } else {
            None
        };
        if let Some(pause) = pause {
            let until = now + pause;
            self.paused_until = Some(self.paused_until.map_or(until, |held| held.max(until)));
        }
    }

    /// Whether probes are paused at `now`.
    #[cfg(test)]
    pub(super) fn paused(&self, now: Instant) -> bool {
        self.paused_until.is_some_and(|until| now < until)
    }
}

/// One host: its lanes and its budget.
#[derive(Debug)]
pub(super) struct Host {
    background: Arc<Semaphore>,
    interactive: Arc<Semaphore>,
    /// The probe budget.
    pub(super) budget: Mutex<Budget>,
}

impl Host {
    /// A host of `forge`, with its lanes and its budget.
    fn new(forge: Forge) -> Self {
        let per_minute = match forge {
            Forge::Github => GITHUB_PROBES_PER_MIN,
            Forge::Gitlab => GITLAB_REQUESTS_PER_MIN,
        };
        Self {
            background: Arc::new(Semaphore::new(BACKGROUND_LANES)),
            interactive: Arc::new(Semaphore::new(INTERACTIVE_LANES)),
            budget: Mutex::new(Budget::new(per_minute)),
        }
    }
}

/// Every host the daemon has called.
#[derive(Debug, Default)]
pub(super) struct Lanes {
    hosts: Mutex<HashMap<String, Arc<Host>>>,
}

impl Lanes {
    /// `host`'s lanes and budget, made when first asked for.
    pub(super) fn of(&self, forge: Forge, host: &str) -> Arc<Host> {
        Arc::clone(
            lock(&self.hosts)
                .entry(host.to_ascii_lowercase())
                .or_insert_with(|| Arc::new(Host::new(forge))),
        )
    }

    /// A lane of `host` in `lane`, held until the permit drops: one CLI
    /// call's.
    pub(super) async fn lane(
        &self,
        forge: Forge,
        host: &str,
        lane: Lane,
    ) -> Option<OwnedSemaphorePermit> {
        let host = self.of(forge, host);
        let semaphore = match lane {
            Lane::Background => &host.background,
            Lane::Interactive => &host.interactive,
        };
        Arc::clone(semaphore).acquire_owned().await.ok()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;

    use super::{
        Budget, GITHUB_PROBES_PER_MIN, GITLAB_REQUESTS_PER_MIN, INTERACTIVE_LANES, Lane, Lanes,
        WINDOW,
    };
    use crate::forge::api::RateHeaders;
    use crate::review::forge::Monitor;
    use crate::state::lock;
    use ensemblr_core::forge::Forge;

    #[tokio::test(start_paused = true)]
    async fn a_budget_admits_up_to_its_requests_a_minute_and_stretches_the_rest() {
        let mut budget = Budget::new(3);
        let start = Instant::now();

        assert!(budget.admit(start, 2));
        assert!(!budget.admit(start + Duration::from_secs(10), 2));
        assert!(budget.admit(start + Duration::from_secs(10), 1));
        assert!(!budget.admit(start + Duration::from_secs(59), 1));
        assert!(budget.admit(start + Duration::from_secs(61), 2));
    }

    #[tokio::test(start_paused = true)]
    async fn a_gitlab_call_outside_the_probes_leaves_them_one_request_less() {
        let monitor = Monitor::new();
        let admits = |forge, host, requests| {
            let host = monitor.inner.lanes.of(forge, host);
            lock(&host.budget).admit(Instant::now(), requests)
        };

        drop(monitor.permit(Forge::Gitlab, "gitlab.com", true).await);
        drop(monitor.permit(Forge::Github, "github.com", true).await);

        assert!(!admits(
            Forge::Gitlab,
            "gitlab.com",
            GITLAB_REQUESTS_PER_MIN
        ));
        assert!(admits(
            Forge::Gitlab,
            "gitlab.com",
            GITLAB_REQUESTS_PER_MIN - 1
        ));
        assert!(
            admits(Forge::Github, "github.com", GITHUB_PROBES_PER_MIN),
            "GitHub's budget is its probes' alone"
        );
        tokio::time::advance(WINDOW).await;
        assert!(admits(Forge::Gitlab, "gitlab.com", GITLAB_REQUESTS_PER_MIN));
    }

    #[tokio::test(start_paused = true)]
    async fn under_the_rate_floor_probes_pause_until_the_window_resets() {
        let mut budget = Budget::new(300);
        let start = Instant::now();
        let rate = RateHeaders {
            limit: Some(5000),
            remaining: Some(400),
            reset_at_s: Some(1_000_090),
            retry_after_s: None,
            next_page: None,
        };

        budget.note(&rate, false, start, 1_000_000);

        assert!(budget.paused(start + Duration::from_secs(89)));
        assert!(!budget.admit(start + Duration::from_secs(89), 1));
        assert!(budget.admit(start + Duration::from_secs(91), 1));
    }

    #[tokio::test(start_paused = true)]
    async fn plenty_of_requests_left_pauses_nothing_and_a_limit_pauses_for_retry_after() {
        let mut budget = Budget::new(300);
        let start = Instant::now();
        let plenty = RateHeaders {
            limit: Some(5000),
            remaining: Some(4000),
            reset_at_s: Some(1_000_090),
            retry_after_s: None,
            next_page: None,
        };
        budget.note(&plenty, false, start, 1_000_000);
        assert!(!budget.paused(start));

        let limited = RateHeaders {
            retry_after_s: Some(30),
            ..plenty
        };
        budget.note(&limited, true, start, 1_000_000);
        assert!(budget.paused(start + Duration::from_secs(29)));
        assert!(!budget.paused(start + Duration::from_secs(31)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_hung_background_lane_does_not_hold_an_interactive_one() {
        let hosts = Lanes::default();
        let mut held = Vec::new();
        for _ in 0..super::BACKGROUND_LANES {
            held.push(
                hosts
                    .lane(Forge::Github, "github.com", Lane::Background)
                    .await
                    .unwrap(),
            );
        }

        let waiting = hosts.lane(Forge::Github, "github.com", Lane::Background);
        assert!(
            tokio::time::timeout(Duration::from_secs(1), waiting)
                .await
                .is_err()
        );
        let mut interactive = Vec::new();
        for _ in 0..INTERACTIVE_LANES {
            interactive.push(
                tokio::time::timeout(
                    Duration::from_secs(1),
                    hosts.lane(Forge::Github, "github.com", Lane::Interactive),
                )
                .await
                .unwrap()
                .unwrap(),
            );
        }
        let other = hosts.lane(Forge::Gitlab, "gitlab.com", Lane::Background);
        assert!(
            tokio::time::timeout(Duration::from_secs(1), other)
                .await
                .is_ok(),
            "another host has lanes of its own"
        );
        drop(held);
    }
}
