//! Timeline entries into the store in batches: one transaction, so one
//! fsync, per tick, never one per entry (ADR 0108).
//!
//! An actor encodes each entry once ([`TimelineRow::new`]) and pushes the
//! row here. The first row after a quiet spell wakes the writer's task,
//! which waits a [`TICK`] for more and writes them all on the blocking
//! pool, [`BATCH`] rows per transaction; while nothing waits it sleeps on a
//! notification, not a timer. At most [`CAPACITY`] rows wait: past that a
//! push waits for room, which slows the actor, and in turn the Harness,
//! rather than dropping entries. A batch that fails is written again a row
//! per transaction, so only the rows that still fail are lost; each is
//! logged and counted.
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
use crate::store::{Store, StoreError, TimelineRow};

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
            let written = write(&mut store, &batch);
            let metrics = &shared.metrics;
            add(&metrics.entries_stored, written.stored);
            add(&metrics.store_commits, written.commits);
            add(&metrics.store_failures, written.failures);
            self.room.add_permits(batch.len());
        }
    }
}

/// What writing a batch came to.
#[derive(Debug, Default, PartialEq, Eq)]
struct Written {
    stored: u64,
    commits: u64,
    failures: u64,
}

/// Writes `batch` in one transaction. One that fails is rolled back whole;
/// when a row may be at fault, each is then written in its own, so only the
/// rows that still fail are lost, and each is logged.
fn write(store: &mut Store, batch: &[TimelineRow]) -> Written {
    let error = match store.append_timeline(batch) {
        Ok(()) => {
            return Written {
                stored: batch.len() as u64,
                commits: 1,
                failures: 0,
            };
        }
        Err(error) => error,
    };
    if !one_row_may_be_at_fault(&error) {
        // A busy or broken store would refuse every row too, each after its
        // own busy wait, and hold up the daemon's stop behind them.
        tracing::error!(%error, rows = batch.len(), "couldn't store timeline entries");
        return Written {
            failures: 1,
            ..Written::default()
        };
    }
    tracing::warn!(%error, rows = batch.len(), "couldn't store a batch of timeline entries; writing each alone");
    let mut written = Written {
        failures: 1,
        ..Written::default()
    };
    for row in batch {
        match store.append_timeline(std::slice::from_ref(row)) {
            Ok(()) => {
                written.stored += 1;
                written.commits += 1;
            }
            Err(error) => {
                tracing::error!(%error, "couldn't store a timeline entry; it is lost");
                written.failures += 1;
            }
        }
    }
    written
}

/// Whether `error` can come from one row of a batch: a constraint it broke,
/// or a body that couldn't be encoded.
fn one_row_may_be_at_fault(error: &StoreError) -> bool {
    match error {
        StoreError::Sql(sql) => {
            sql.sqlite_error_code() == Some(rusqlite::ffi::ErrorCode::ConstraintViolation)
        }
        StoreError::Encode(_) => true,
        StoreError::Log(_) => false,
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

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

    use super::{Written, write};
    use crate::store::{Store, TimelineRow};

    fn row(seq: u64) -> TimelineRow {
        let session: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap();
        let entry = TimelineEntry {
            seq: TimelineSeq(seq),
            turn: 1,
            at: 0,
            parent_call: None,
            kind: EntryKind::Text {
                text: format!("entry {seq}"),
                incomplete: false,
            },
        };
        TimelineRow::new(session, &entry).unwrap()
    }

    #[test]
    fn a_batch_with_one_bad_row_still_stores_every_other() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("ensemblr.db")).unwrap();
        store.append_timeline(&[row(3)]).unwrap();

        let written = write(&mut store, &[row(1), row(2), row(3), row(4)]);

        assert_eq!(
            written,
            Written {
                stored: 3,
                commits: 3,
                failures: 2,
            }
        );
        let count: i64 = store
            .read(|sql| Ok(sql.query_row("SELECT COUNT(*) FROM timeline", [], |row| row.get(0))?))
            .unwrap();
        assert_eq!(count, 4);
    }

    #[test]
    fn a_batch_a_locked_store_refused_is_not_tried_again_row_by_row() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ensemblr.db");
        let mut store = Store::open(&path).unwrap();
        let holder = rusqlite::Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE").unwrap();

        let written = write(&mut store, &[row(1), row(2), row(3)]);

        assert_eq!(
            written,
            Written {
                stored: 0,
                commits: 0,
                failures: 1,
            }
        );
    }
}
