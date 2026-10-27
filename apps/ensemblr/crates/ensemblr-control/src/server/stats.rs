//! What the server counts for `ControlStatus` and the bench's budget
//! (ADR 0108): every call it answered, and a histogram of the non-blocking
//! ones from the request read to the answer written. A wait is as long as
//! its caller asks, so the blocking ops count but aren't timed, nor are the
//! Concierge Bridge's long poll and `message_concierge`, which wait on
//! Concierge's daemon.
//!
//! The histogram is lock-free: 16 buckets for each power of two of
//! microseconds, so a percentile is within about 6 % of the truth, read as
//! the bucket's upper bound.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::op::Op;

/// Sub-buckets per power of two.
const SUB: u32 = 16;
/// The buckets: 16 exact ones below 16 µs, then 16 for each power of two
/// up to `u64::MAX`.
const BUCKETS: usize = 976;

/// Whether `op`'s calls are timed: not a blocking op's, and not the two
/// that wait on Concierge's daemon (ADR 0124), the long poll and a message
/// waiting for its acknowledgement.
fn timed(op: Op) -> bool {
    !op.def().blocking && !matches!(op, Op::TakeConciergeMessages | Op::MessageConcierge)
}

/// The counters.
pub(super) struct Stats {
    dispatched: AtomicU64,
    buckets: [AtomicU64; BUCKETS],
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            dispatched: AtomicU64::new(0),
            buckets: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }
}

impl fmt::Debug for Stats {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Stats")
            .field("dispatched", &self.dispatched())
            .field("p99_us", &self.p99_us())
            .finish()
    }
}

impl Stats {
    /// A call to `op` answered `took` after its request was read.
    pub(super) fn answered(&self, op: Op, took: Duration) {
        self.dispatched.fetch_add(1, Ordering::Relaxed);
        if timed(op) {
            let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
            if let Some(bucket) = self.buckets.get(index(micros)) {
                bucket.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// How many calls were answered.
    pub(super) fn dispatched(&self) -> u64 {
        self.dispatched.load(Ordering::Relaxed)
    }

    /// The timed calls' p99 in microseconds; 0 before the first.
    pub(super) fn p99_us(&self) -> u64 {
        let counts: Vec<u64> = self
            .buckets
            .iter()
            .map(|bucket| bucket.load(Ordering::Relaxed))
            .collect();
        let total: u64 = counts.iter().sum();
        if total == 0 {
            return 0;
        }
        let rank = total.saturating_mul(99).div_ceil(100);
        let mut seen = 0;
        for (at, count) in counts.iter().enumerate() {
            seen += count;
            if seen >= rank {
                return upper(at);
            }
        }
        u64::MAX
    }
}

/// The bucket `micros` falls in.
fn index(micros: u64) -> usize {
    if micros < u64::from(SUB) {
        return usize::try_from(micros).unwrap_or(0);
    }
    let top = micros.ilog2();
    let shift = top - 4;
    let sub = (micros >> shift) & u64::from(SUB - 1);
    usize::try_from(u64::from(top - 3) * u64::from(SUB) + sub).unwrap_or(BUCKETS - 1)
}

/// The largest value bucket `at` holds.
fn upper(at: usize) -> u64 {
    let at = u64::try_from(at).unwrap_or(u64::MAX);
    let sub = u64::from(SUB);
    if at < sub {
        return at;
    }
    let (group, within) = (at / sub, at % sub);
    // The top bucket's bound is 2^64 - 1, which only u128 holds before the -1.
    let bound = (u128::from(sub + within + 1) << (group - 1)) - 1;
    u64::try_from(bound).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{BUCKETS, Stats, index, upper};
    use crate::op::Op;

    #[test]
    fn every_value_lands_in_a_bucket_whose_bound_holds_it() {
        for micros in [
            0,
            1,
            15,
            16,
            17,
            31,
            32,
            33,
            100,
            4_999,
            5_000,
            1 << 40,
            u64::MAX,
        ] {
            let at = index(micros);
            assert!(at < BUCKETS, "{micros}");
            assert!(upper(at) >= micros, "{micros}");
            if at > 0 {
                assert!(upper(at - 1) < micros, "{micros}");
            }
        }
    }

    #[test]
    fn the_p99_reads_the_slow_hundredth_and_skips_the_waits() {
        let stats = Stats::default();
        assert_eq!(stats.p99_us(), 0);
        for _ in 0..98 {
            stats.answered(Op::GetWorkspaceStatus, Duration::from_micros(100));
        }
        stats.answered(Op::GetWorkspaceStatus, Duration::from_micros(3_000));
        stats.answered(Op::GetWorkspaceStatus, Duration::from_micros(9_000));
        stats.answered(Op::WaitForAgents, Duration::from_secs(60));
        stats.answered(Op::TakeConciergeMessages, Duration::from_secs(25));
        stats.answered(Op::MessageConcierge, Duration::from_secs(30));

        assert_eq!(stats.dispatched(), 103);
        let p99 = stats.p99_us();
        assert!((3_000..3_200).contains(&p99), "{p99}");
    }
}
