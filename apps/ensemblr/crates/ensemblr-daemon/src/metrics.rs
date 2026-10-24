//! What the daemon has done since it started, as counters anything may
//! bump without a lock; `Request::Metrics` reads them (the bench,
//! ADR 0108).

use std::sync::atomic::{AtomicU64, Ordering};

use ensemblr_protocol::DaemonMetrics;

/// The counters. Each is [`DaemonMetrics`]' field of the same name.
#[derive(Debug, Default)]
pub(crate) struct Metrics {
    pub(crate) events_in: AtomicU64,
    pub(crate) deltas_in: AtomicU64,
    pub(crate) entries_stored: AtomicU64,
    pub(crate) store_commits: AtomicU64,
    pub(crate) store_failures: AtomicU64,
    pub(crate) frames_out: AtomicU64,
    pub(crate) bytes_out: AtomicU64,
    pub(crate) resyncs: AtomicU64,
    /// A gauge: Sessions with a Harness running now.
    pub(crate) sessions: AtomicU64,
}

/// Adds `n` to `counter`. Only totals are read, so no ordering is needed.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "step 0: part B counts what it does")
)]
pub(crate) fn add(counter: &AtomicU64, n: u64) {
    counter.fetch_add(n, Ordering::Relaxed);
}

impl Metrics {
    /// The counters as they are now.
    pub(crate) fn snapshot(&self) -> DaemonMetrics {
        let read = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        DaemonMetrics {
            events_in: read(&self.events_in),
            deltas_in: read(&self.deltas_in),
            entries_stored: read(&self.entries_stored),
            store_commits: read(&self.store_commits),
            store_failures: read(&self.store_failures),
            frames_out: read(&self.frames_out),
            bytes_out: read(&self.bytes_out),
            resyncs: read(&self.resyncs),
            sessions: read(&self.sessions),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Metrics, add};

    #[test]
    fn a_snapshot_reads_each_counter() {
        let metrics = Metrics::default();
        add(&metrics.events_in, 3);
        add(&metrics.events_in, 2);
        add(&metrics.resyncs, 1);

        let snapshot = metrics.snapshot();

        assert_eq!((snapshot.events_in, snapshot.resyncs), (5, 1));
        assert_eq!(snapshot.bytes_out, 0);
    }
}
