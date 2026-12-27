//! Per-credential request budget: the instance's own rate window when its
//! headers give one, else a local one, and server-directed backoff.
use std::time::Duration;
use tokio::time::Instant;

/// Kaneo's default calls per window for a key, held locally when the instance
/// sends no rate headers.
const LOCAL_LIMIT: u32 = 100;
/// How long a key's window lasts when the instance doesn't say.
pub(crate) const WINDOW: Duration = Duration::from_secs(60);
/// A background sync leaves one part in this many of the instance's limit
/// unspent.
const USER_SHARE: u32 = 5;

/// Whether the caller may proceed or must resume later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Ready,
    Wait(Duration),
    StopForNow,
}

/// Who spends a call, which decides how much of the window it may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spender {
    /// The user's and agents' reads and writes, which may spend to zero.
    User,
    /// A sync, which leaves a fifth of the limit to the user.
    Sync,
}

/// What an answer's rate headers say about the key's window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Quota {
    /// Calls per window.
    pub limit: Option<u32>,
    /// Calls left in this window.
    pub remaining: Option<u32>,
    /// Time from the answer to the window's end.
    pub resets_in: Option<Duration>,
}

/// A stretch of time, kept as start and length so that any representable
/// header is safe to add.
#[derive(Debug, Clone, Copy)]
struct Span {
    from: Instant,
    length: Duration,
}

impl Span {
    /// Returns what is left of the stretch at `now`.
    fn left(self, now: Instant) -> Duration {
        self.length
            .saturating_sub(now.saturating_duration_since(self.from))
    }
}

/// The instance's window as its last answer described it.
#[derive(Debug, Clone, Copy)]
struct Window {
    span: Span,
    remaining: u32,
    kept: u32,
}

/// A request budget shared by every caller of one credential.
#[derive(Debug, Default)]
pub struct Pacer {
    count: u32,
    last: Option<Instant>,
    window: Option<Window>,
    retry: Option<Span>,
    uncounted: bool,
}

impl Pacer {
    /// Creates an empty request window.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Says whether the instance counts this credential's calls: it counts an
    /// API key's and not a browser session's, which then has no local cap.
    pub fn counted(&mut self, counted: bool) {
        self.uncounted = !counted;
    }

    /// Reserves one call for `spender`, or reports why it must wait; `now`
    /// comes from tokio time.
    pub fn reserve(&mut self, now: Instant, spender: Spender) -> Decision {
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) >= WINDOW)
        {
            self.count = 0;
        }
        if let Some(wait) = self.backoff(now) {
            return Decision::Wait(wait);
        }
        self.window = self.window.filter(|w| !w.span.left(now).is_zero());
        if let Some(window) = &mut self.window {
            let kept = match spender {
                Spender::User => 0,
                Spender::Sync => window.kept,
            };
            if window.remaining <= kept {
                return Decision::Wait(window.span.left(now));
            }
            window.remaining -= 1;
        } else if !self.uncounted && self.count >= LOCAL_LIMIT {
            return Decision::StopForNow;
        }
        self.count = self.count.saturating_add(1);
        self.last = Some(now);
        Decision::Ready
    }

    /// Returns what is left at `now` of a server-directed backoff.
    fn backoff(&self, now: Instant) -> Option<Duration> {
        self.retry
            .map(|retry| retry.left(now))
            .filter(|wait| !wait.is_zero())
    }

    /// Returns how long a sync must still wait at `now`, spending nothing:
    /// the backoff, else the rest of a window spent down to the user's share.
    /// `None` when no deadline is known.
    #[must_use]
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.backoff(now).or_else(|| {
            self.window
                .filter(|window| window.remaining <= window.kept)
                .map(|window| window.span.left(now))
                .filter(|wait| !wait.is_zero())
        })
    }

    /// Takes the instance's word at `now`: `quota` replaces what was held,
    /// higher or lower, and `retry_after` extends any backoff.
    pub fn observe(&mut self, now: Instant, quota: Quota, retry_after: Option<Duration>) {
        if let Some(remaining) = quota.remaining {
            self.window = Some(Window {
                span: Span {
                    from: now,
                    length: quota.resets_in.unwrap_or(WINDOW),
                },
                remaining,
                kept: quota.limit.map_or(0, |limit| limit / USER_SHARE),
            });
            self.count = 0;
        }
        if let Some(wait) = retry_after {
            let held = self.retry.map_or(Duration::ZERO, |retry| retry.left(now));
            self.retry = Some(Span {
                from: now,
                length: held.max(wait),
            });
        }
    }

    /// Records a 429 at `now`: nothing goes before `retry_after`, or a whole
    /// window when the refusal names no time.
    pub fn refused(&mut self, now: Instant, retry_after: Option<Duration>) {
        self.observe(now, Quota::default(), Some(retry_after.unwrap_or(WINDOW)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a quota of `remaining` of `limit` calls, resetting in `seconds`.
    fn quota(limit: u32, remaining: u32, seconds: u64) -> Quota {
        Quota {
            limit: Some(limit),
            remaining: Some(remaining),
            resets_in: Some(Duration::from_secs(seconds)),
        }
    }

    /// Verifies the sliding local budget with paused time.
    #[tokio::test(start_paused = true)]
    async fn quota_backoff_and_sliding_window() {
        let mut p = Pacer::new();
        for _ in 0..100 {
            assert_eq!(p.reserve(Instant::now(), Spender::Sync), Decision::Ready);
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        assert_eq!(
            p.reserve(Instant::now(), Spender::User),
            Decision::StopForNow
        );
        tokio::time::advance(Duration::from_secs(60)).await;
        assert_eq!(p.reserve(Instant::now(), Spender::User), Decision::Ready);
    }

    /// Verifies a spent window waits for its reset, and a new one allows more.
    #[tokio::test(start_paused = true)]
    async fn the_instances_window_is_the_truth() {
        let mut p = Pacer::new();
        p.observe(Instant::now(), quota(100, 0, 40), None);
        assert_eq!(
            p.reserve(Instant::now(), Spender::User),
            Decision::Wait(Duration::from_secs(40))
        );
        p.observe(Instant::now(), quota(100, 99, 60), None);
        assert_eq!(p.reserve(Instant::now(), Spender::User), Decision::Ready);
        p.observe(Instant::now(), quota(100, 0, 40), None);
        tokio::time::advance(Duration::from_secs(40)).await;
        assert_eq!(p.reserve(Instant::now(), Spender::User), Decision::Ready);
    }

    /// Verifies a sync stops at a fifth of any limit and the user goes on.
    #[tokio::test(start_paused = true)]
    async fn a_sync_keeps_a_fifth_for_the_user() {
        for (limit, kept) in [(100, 20), (10, 2), (3, 0)] {
            let mut p = Pacer::new();
            p.observe(Instant::now(), quota(limit, kept, 60), None);
            assert_eq!(
                p.reserve(Instant::now(), Spender::Sync),
                Decision::Wait(Duration::from_secs(60))
            );
            for _ in 0..kept {
                assert_eq!(p.reserve(Instant::now(), Spender::User), Decision::Ready);
            }
            assert_ne!(p.reserve(Instant::now(), Spender::User), Decision::Ready);
        }
    }

    /// Verifies an uncounted credential has no local cap but still backs off.
    #[tokio::test(start_paused = true)]
    async fn a_session_has_no_cap_but_backs_off() {
        let mut p = Pacer::new();
        p.counted(false);
        for _ in 0..500 {
            assert_eq!(p.reserve(Instant::now(), Spender::Sync), Decision::Ready);
        }
        p.refused(Instant::now(), None);
        assert_eq!(
            p.reserve(Instant::now(), Spender::User),
            Decision::Wait(Duration::from_secs(60))
        );
    }

    /// Verifies an oversized server retry duration neither panics nor permits an early retry.
    #[tokio::test(start_paused = true)]
    async fn oversized_retry_duration_remains_blocked() {
        let mut pacer = Pacer::new();
        let huge = Duration::from_secs(u64::MAX);
        pacer.observe(Instant::now(), Quota::default(), Some(huge));
        assert_eq!(
            pacer.reserve(Instant::now(), Spender::User),
            Decision::Wait(huge)
        );
        tokio::time::advance(Duration::from_secs(60)).await;
        let remaining = huge.saturating_sub(Duration::from_secs(60));
        assert_eq!(
            pacer.reserve(Instant::now(), Spender::User),
            Decision::Wait(remaining)
        );
        pacer.observe(
            Instant::now(),
            Quota::default(),
            Some(Duration::from_secs(1)),
        );
        assert_eq!(
            pacer.reserve(Instant::now(), Spender::User),
            Decision::Wait(remaining)
        );
    }
}
