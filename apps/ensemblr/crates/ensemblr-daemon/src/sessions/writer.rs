//! Timeline entries into the store in batches: one transaction, so one
//! fsync, per tick, never one per entry (ADR 0108).
//!
//! An actor encodes each entry once ([`TimelineRow::new`]) and pushes the
//! row here. The first row after a quiet spell wakes the writer's task,
//! which waits a [`TICK`] for more and writes them all on the blocking
//! pool, [`BATCH`] rows per transaction; while nothing waits it sleeps on a
//! notification, not a timer. At most [`CAPACITY`] rows wait: past that a
//! push waits for room, which slows the actor, and in turn the Harness,
//! rather than dropping entries. Rows a busy store or a full disk refused
//! wait and are written again after [`RETRY`]. A batch that fails any other
//! way is written again a row per transaction, so only the rows that still
//! fail are lost; each failure is logged and counted.
//! Text still being written is never stored, and a daemon that crashes
//! loses at most a tick of entries. One that stops writes what waits
//! first, and again once the rest has stopped; only a store that takes
//! nothing for the daemon's whole grace for it loses them, and the daemon
//! logs how many.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use ensemblr_log::LogError;
use rusqlite::ErrorCode;
use tokio::sync::{Notify, Semaphore};

use crate::daemon::STORE_GRACE;
use crate::metrics::add;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::{Store, StoreError, TimelineRow};

/// How long the writer gathers rows before it writes them.
pub(crate) const TICK: Duration = Duration::from_millis(50);
/// How long rows the store couldn't take yet wait before they are written
/// again.
const RETRY: Duration = Duration::from_millis(500);
/// How long a stopping daemon's flush asks a store again. It outlasts the
/// daemon's grace for the flush, so a daemon that gives up first still
/// counts the rows left as lost.
const STOP_WAIT: Duration = Duration::from_secs(STORE_GRACE.as_secs() + 1);
/// The most rows one transaction writes.
const BATCH: usize = 1024;
/// The most rows that may wait.
const CAPACITY: usize = 4096;

/// The rows waiting to be written.
#[derive(Debug)]
pub(crate) struct EntryWriter {
    rows: Mutex<Vec<TimelineRow>>,
    /// The rows a flush has taken and not yet written or put back.
    writing: AtomicUsize,
    wake: Notify,
    room: Semaphore,
    /// Set once the daemon stops.
    stopping: AtomicBool,
}

impl EntryWriter {
    /// Nothing waiting.
    pub(crate) fn new() -> Self {
        Self {
            rows: Mutex::default(),
            writing: AtomicUsize::new(0),
            wake: Notify::new(),
            room: Semaphore::new(CAPACITY),
            stopping: AtomicBool::new(false),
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
        lock(&self.rows).len() + self.writing.load(Ordering::Acquire)
    }

    /// Records that the daemon is stopping, for [`Self::settle`].
    pub(crate) fn stop(&self) {
        self.stopping.store(true, Ordering::Release);
    }

    /// Writes every row waiting into the store of the daemon in `shared`. A
    /// stopping daemon, which may have no task left to write what a busy store
    /// or a full disk refused, blocks here and asks again every [`RETRY`]
    /// until the store has taken every row or [`STOP_WAIT`] ran out.
    pub(crate) fn settle(&self, shared: &Shared) {
        let give_up = Instant::now() + STOP_WAIT;
        while self.flush(shared)
            && self.stopping.load(Ordering::Acquire)
            && Instant::now() < give_up
        {
            std::thread::sleep(RETRY);
        }
    }

    /// Writes every row waiting, [`BATCH`] per transaction. It takes them
    /// under the store's lock, so once it returns every row pushed before
    /// it is written, failed, or waiting to be written again.
    ///
    /// Returns whether the store couldn't take some yet: those are back in
    /// front of the queue, their room still taken, and the writer's task
    /// has been woken for them.
    pub(crate) fn flush(&self, shared: &Shared) -> bool {
        let mut store = shared.state.store();
        loop {
            let batch = {
                let mut rows = lock(&self.rows);
                let batch: Vec<TimelineRow> = if rows.len() <= BATCH {
                    std::mem::take(&mut *rows)
                } else {
                    rows.drain(..BATCH).collect()
                };
                self.writing.store(batch.len(), Ordering::Release);
                batch
            };
            if batch.is_empty() {
                return false;
            }
            let taken = batch.len();
            let written = write(&mut store, batch);
            let metrics = &shared.metrics;
            add(&metrics.entries_stored, written.stored);
            add(&metrics.store_commits, written.commits);
            add(&metrics.store_failures, written.failures);
            self.room.add_permits(taken - written.kept.len());
            let kept = !written.kept.is_empty();
            {
                let mut rows = lock(&self.rows);
                rows.splice(0..0, written.kept);
                self.writing.store(0, Ordering::Release);
            }
            if kept {
                self.wake.notify_one();
                return true;
            }
        }
    }
}

/// What writing a batch came to.
#[derive(Debug, Default)]
struct Written {
    stored: u64,
    commits: u64,
    failures: u64,
    /// The rows to write again, in order.
    kept: Vec<TimelineRow>,
}

/// Writes `batch` in one transaction. One that fails is rolled back whole:
/// a store that can't take it yet keeps every row, and when a row may be at
/// fault, each is then written in its own, so only the rows that still fail
/// are lost. Any other failure loses the batch: a broken store would refuse
/// every row too, and hold up the daemon's stop behind them. Each failure is
/// logged.
fn write(store: &mut Store, batch: Vec<TimelineRow>) -> Written {
    let error = match store.append_timeline(&batch) {
        Ok(()) => {
            return Written {
                stored: batch.len() as u64,
                commits: 1,
                ..Written::default()
            };
        }
        Err(error) => error,
    };
    let mut written = Written {
        failures: 1,
        ..Written::default()
    };
    if passes_in_time(&error) {
        tracing::warn!(%error, rows = batch.len(), "couldn't store timeline entries yet; keeping them");
        written.kept = batch;
        return written;
    }
    if !one_row_may_be_at_fault(&error) {
        tracing::error!(%error, rows = batch.len(), "couldn't store timeline entries");
        return written;
    }
    tracing::warn!(%error, rows = batch.len(), "couldn't store a batch of timeline entries; writing each alone");
    let mut rows = batch.into_iter();
    while let Some(row) = rows.next() {
        match store.append_timeline(std::slice::from_ref(&row)) {
            Ok(()) => {
                written.stored += 1;
                written.commits += 1;
            }
            Err(error) if passes_in_time(&error) => {
                tracing::warn!(%error, "couldn't store timeline entries yet; keeping them");
                written.failures += 1;
                written.kept = std::iter::once(row).chain(rows.by_ref()).collect();
            }
            Err(error) => {
                tracing::error!(%error, "couldn't store a timeline entry; it is lost");
                written.failures += 1;
            }
        }
    }
    written
}

/// Whether `error` is the store being unable to write for now, another
/// writer holding it or its disk full, rather than anything about the rows.
fn passes_in_time(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::Sql(sql) | StoreError::Log(LogError::Database(sql))
            if matches!(
                sql.sqlite_error_code(),
                Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked | ErrorCode::DiskFull)
            )
    )
}

/// Whether `error` can come from one row of a batch: a constraint it broke,
/// or a body that couldn't be encoded.
fn one_row_may_be_at_fault(error: &StoreError) -> bool {
    match error {
        StoreError::Sql(sql) => sql.sqlite_error_code() == Some(ErrorCode::ConstraintViolation),
        StoreError::Encode(_) => true,
        StoreError::Log(_) | StoreError::Refused(_) => false,
    }
}

/// The writer's task: a batch a [`TICK`] after the first row, and rows the
/// store couldn't take again a [`RETRY`] later, until the daemon has gone.
pub(crate) async fn run(writer: Arc<EntryWriter>, shared: Weak<Shared>) {
    loop {
        writer.wake.notified().await;
        tokio::time::sleep(TICK).await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let batch = Arc::clone(&writer);
        match tokio::task::spawn_blocking(move || batch.flush(&shared)).await {
            Ok(true) => tokio::time::sleep(RETRY).await,
            Ok(false) => {}
            Err(error) => tracing::error!(%error, "writing timeline entries panicked"),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use ensemblr_core::SessionId;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

    use super::{EntryWriter, Written, write};
    use crate::control::ops::workspace::tests::open_harnessless;
    use crate::store::{Store, TimelineRow};

    /// The Session [`row`]'s entries are of.
    pub(crate) fn session() -> SessionId {
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap()
    }

    /// A stored text entry of [`session`] at `seq`.
    pub(crate) fn row(seq: u64) -> TimelineRow {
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
        TimelineRow::new(session(), &entry).unwrap()
    }

    /// `written`'s rows stored, commits, failures and rows kept.
    fn counts(written: &Written) -> (u64, u64, u64, usize) {
        (
            written.stored,
            written.commits,
            written.failures,
            written.kept.len(),
        )
    }

    #[test]
    fn a_batch_with_one_bad_row_still_stores_every_other() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("ensemblr.db")).unwrap();
        store.append_timeline(&[row(3)]).unwrap();

        let written = write(&mut store, vec![row(1), row(2), row(3), row(4)]);

        assert_eq!(counts(&written), (3, 3, 2, 0));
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

        let written = write(&mut store, vec![row(1), row(2), row(3)]);

        assert_eq!(counts(&written), (0, 0, 1, 3));
    }

    #[tokio::test]
    async fn a_stopping_daemons_flush_waits_for_a_busy_store_to_free() {
        let temp = tempfile::tempdir().unwrap();
        let shared = open_harnessless(temp.path());
        shared
            .state
            .store()
            .local(|sql| Ok(sql.busy_timeout(Duration::ZERO)?))
            .unwrap();
        let writer = Arc::new(EntryWriter::new());
        writer.push(row(1)).await;
        writer.stop();
        let holder = rusqlite::Connection::open(shared.config.places.database()).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE").unwrap();

        let settling = {
            let (writer, shared) = (Arc::clone(&writer), Arc::clone(&shared));
            tokio::task::spawn_blocking(move || writer.settle(&shared))
        };
        tokio::time::timeout(crate::PATIENCE, async {
            while shared.metrics.store_failures.load(Ordering::Relaxed) == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        holder.execute_batch("COMMIT").unwrap();
        settling.await.unwrap();

        assert_eq!(writer.waiting(), 0);
    }

    #[tokio::test]
    async fn rows_a_busy_store_refused_are_written_once_it_frees() {
        let temp = tempfile::tempdir().unwrap();
        let shared = open_harnessless(temp.path());
        shared
            .state
            .store()
            .local(|sql| Ok(sql.busy_timeout(Duration::ZERO)?))
            .unwrap();
        let writer = EntryWriter::new();
        writer.push(row(1)).await;
        writer.push(row(2)).await;
        let holder = rusqlite::Connection::open(shared.config.places.database()).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE").unwrap();

        writer.flush(&shared);

        assert_eq!(writer.waiting(), 2);
        holder.execute_batch("ROLLBACK").unwrap();
        writer.flush(&shared);
        assert_eq!(writer.waiting(), 0);
        let count: i64 = shared
            .state
            .store()
            .read(|sql| Ok(sql.query_row("SELECT COUNT(*) FROM timeline", [], |row| row.get(0))?))
            .unwrap();
        assert_eq!(count, 2);
    }
}
