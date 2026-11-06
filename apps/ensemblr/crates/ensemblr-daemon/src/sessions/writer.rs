//! Timeline entries into the store in batches: one transaction, so one
//! fsync, per tick, never one per entry (ADR 0108).
//!
//! An actor encodes each entry once ([`TimelineRow::new`]) and pushes the
//! row here. The first row after a quiet spell wakes the writer's task,
//! which waits a [`TICK`] for more and writes them all on the blocking
//! pool, [`BATCH`] rows per transaction; while nothing waits it sleeps on a
//! notification, not a timer. At most [`CAPACITY`] rows wait: past that a
//! push waits for room, which slows the actor, and in turn the Harness,
//! rather than dropping entries. A failed write is logged and counted.
//! Text still being written is never stored, and a daemon that crashes
//! loses at most a tick of entries. One that stops writes what waits
//! first, and again once the rest has stopped; only a store that takes
//! nothing for the daemon's whole grace for it loses them, and the daemon
//! logs how many.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use tokio::sync::{Notify, Semaphore};

use crate::metrics::add;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::TimelineRow;

/// How long the writer gathers rows before it writes them.
pub(crate) const TICK: Duration = Duration::from_millis(50);
/// The most rows one transaction writes.
const BATCH: usize = 1024;
/// The most rows that may wait.
const CAPACITY: usize = 4096;

/// The rows waiting to be written.
#[derive(Debug)]
pub(crate) struct EntryWriter {
    rows: Mutex<Vec<TimelineRow>>,
    wake: Notify,
    room: Semaphore,
}

impl EntryWriter {
    /// Nothing waiting.
    pub(crate) fn new() -> Self {
        Self {
            rows: Mutex::default(),
            wake: Notify::new(),
            room: Semaphore::new(CAPACITY),
        }
    }

    /// Queues `row`, waiting for room when [`CAPACITY`] rows wait.
    pub(crate) async fn push(&self, row: TimelineRow) {
        // The semaphore is never closed.
        if let Ok(permit) = self.room.acquire().await {
            permit.forget();
        }
        let first = {
            let mut rows = lock(&self.rows);
            rows.push(row);
            rows.len() == 1
        };
        if first {
            self.wake.notify_one();
        }
    }

    /// How many rows wait to be written.
    pub(crate) fn waiting(&self) -> usize {
        lock(&self.rows).len()
    }

    /// Writes every row waiting, [`BATCH`] per transaction. It takes them
    /// under the store's lock, so once it returns every row pushed before
    /// it is written, or failed.
    pub(crate) fn flush(&self, shared: &Shared) {
        let mut store = shared.state.store();
        loop {
            let batch = {
                let mut rows = lock(&self.rows);
                if rows.len() <= BATCH {
                    std::mem::take(&mut *rows)
                } else {
                    rows.drain(..BATCH).collect()
                }
            };
            if batch.is_empty() {
                return;
            }
            let count = batch.len();
            let metrics = &shared.metrics;
            match store.append_timeline(&batch) {
                Ok(()) => {
                    add(&metrics.entries_stored, count as u64);
                    add(&metrics.store_commits, 1);
                }
                Err(error) => {
                    tracing::error!(%error, rows = count, "couldn't store timeline entries");
                    add(&metrics.store_failures, 1);
                }
            }
            self.room.add_permits(count);
        }
    }
}

/// The writer's task: a batch a [`TICK`] after the first row, until the
/// daemon has gone.
pub(crate) async fn run(writer: Arc<EntryWriter>, shared: Weak<Shared>) {
    loop {
        writer.wake.notified().await;
        tokio::time::sleep(TICK).await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let batch = Arc::clone(&writer);
        if let Err(error) = tokio::task::spawn_blocking(move || batch.flush(&shared)).await {
            tracing::error!(%error, "writing timeline entries panicked");
        }
    }
}
