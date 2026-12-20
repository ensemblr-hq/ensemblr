//! Per-credential sliding inactivity window and server-directed backoff.
use std::time::Duration;
use tokio::time::Instant;
/// Whether the caller may proceed or must resume later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Ready,
    Wait(Duration),
    StopForNow,
}
/// A request budget shared by every caller of one credential.
#[derive(Debug, Default)]
pub struct Pacer {
    count: u32,
    remaining: Option<u32>,
    last: Option<Instant>,
    retry: Option<Instant>,
}
impl Pacer {
    /// Creates an empty request window.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    /// Reserves one call, or reports why it must wait; `now` comes from tokio time.
    pub fn reserve(&mut self, now: Instant) -> Decision {
        if self
            .last
            .is_some_and(|last| now.duration_since(last) >= Duration::from_secs(60))
        {
            self.count = 0;
            self.remaining = None;
        }
        if let Some(until) = self.retry.filter(|until| *until > now) {
            return Decision::Wait(until - now);
        }
        if self.count >= 100 || self.remaining == Some(0) {
            return Decision::StopForNow;
        }
        self.count += 1;
        self.remaining = self.remaining.map(|n| n.saturating_sub(1));
        self.last = Some(now);
        Decision::Ready
    }
    /// Incorporates response headers at `now`, lowering quota and extending retry deadlines.
    pub fn observe(&mut self, now: Instant, remaining: Option<u32>, retry_after: Option<Duration>) {
        if let Some(n) = remaining {
            self.remaining = Some(self.remaining.map_or(n, |old| old.min(n)));
            self.last = Some(now);
        }
        if let Some(wait) = retry_after {
            self.retry = Some(self.retry.map_or(now + wait, |old| old.max(now + wait)));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test(start_paused = true)]
    async fn quota_backoff_and_sliding_window() {
        let mut p = Pacer::new();
        for _ in 0..100 {
            assert_eq!(p.reserve(Instant::now()), Decision::Ready);
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        assert_eq!(p.reserve(Instant::now()), Decision::StopForNow);
        tokio::time::advance(Duration::from_secs(60)).await;
        assert_eq!(p.reserve(Instant::now()), Decision::Ready);
        p.observe(Instant::now(), Some(0), None);
        assert_eq!(p.reserve(Instant::now()), Decision::StopForNow);
        tokio::time::advance(Duration::from_secs(60)).await;
        p.observe(Instant::now(), None, Some(Duration::from_secs(10)));
        assert_eq!(
            p.reserve(Instant::now()),
            Decision::Wait(Duration::from_secs(10))
        );
        tokio::time::advance(Duration::from_secs(10)).await;
        assert_eq!(p.reserve(Instant::now()), Decision::Ready);
    }
}
