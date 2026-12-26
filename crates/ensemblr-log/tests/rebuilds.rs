//! The late-event rule with a toy projection: one register per scope that
//! keeps the last value written in log order, and how often it was folded.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ensemblr_base::MachineId;
use ensemblr_event::{Clock, EventId, Hlc, Recorded};
use ensemblr_log::{
    Continuity, Entry, Inserted, LOG_V1, Log, LogError, Projection, Rebuilds, Rebuilt, ScopeKey,
    Subjects, fold_local,
};
use rusqlite::{Transaction, params};
use tempfile::TempDir;
use uuid::Uuid;

const REGISTERS: &str = "CREATE TABLE registers (
    scope INTEGER PRIMARY KEY,
    value TEXT NOT NULL,
    folds INTEGER NOT NULL
) STRICT;";

#[derive(Debug, Clone)]
struct FixedClock(Arc<AtomicU64>);

impl Clock for FixedClock {
    fn now_millis(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Payloads `<scope>:<value>`; anything else is unreadable.
#[derive(Debug, Default)]
struct Registers {
    cleared: Vec<i64>,
}

impl Projection for Registers {
    type Event = (i64, String);
    type Scope = i64;
    type Error = LogError;

    fn read(&self, payload: &str) -> Option<(i64, String)> {
        let (scope, value) = payload.split_once(':')?;
        Some((scope.parse().ok()?, value.to_owned()))
    }

    fn scope(&self, event: &(i64, String)) -> Option<i64> {
        Some(event.0)
    }

    fn key(&self, scope: i64) -> ScopeKey {
        ScopeKey {
            kind: 7,
            id: Uuid::from_u128(u128::try_from(scope).unwrap()),
        }
    }

    fn apply(
        &mut self,
        transaction: &Transaction<'_>,
        _entry: Entry,
        (scope, value): &(i64, String),
    ) -> Result<(), LogError> {
        transaction.execute(
            "INSERT INTO registers (scope, value, folds) VALUES (?1, ?2, 1)
             ON CONFLICT (scope) DO UPDATE SET value = excluded.value, folds = folds + 1",
            params![scope, value],
        )?;
        Ok(())
    }

    fn clear(&mut self, transaction: &Transaction<'_>, scope: i64) -> Result<(), LogError> {
        self.cleared.push(scope);
        transaction.execute("DELETE FROM registers WHERE scope = ?1", params![scope])?;
        Ok(())
    }
}

fn open() -> (TempDir, Log) {
    let directory = tempfile::tempdir().unwrap();
    let log = Log::open(
        directory.path().join("log.db"),
        &[LOG_V1, REGISTERS],
        Subjects::Tagged { known: &[] },
        FixedClock(Arc::new(AtomicU64::new(1_000_000))),
    )
    .unwrap();
    (directory, log)
}

/// Appends `payload` to `log` as this Machine's event and folds it into
/// `registers`.
fn own(log: &mut Log, registers: &mut Registers, payload: &str) {
    log.write(|write| {
        let (_, entry) = write.append(None, payload)?;
        let event = registers.read(payload).unwrap();
        fold_local(write.sql(), registers, entry, &event)
    })
    .unwrap();
}

/// Machine `machine`'s events `payloads`, numbered from `first`, all at
/// `millis`, taken in as one batch.
fn batch(
    log: &mut Log,
    registers: &mut Registers,
    machine: u128,
    millis: u64,
    payloads: &[&str],
) -> Rebuilt<i64> {
    log.write(|write| {
        let mut rebuilds = Rebuilds::new();
        for (counter, (sequence, payload)) in (1_u64..).zip(payloads).enumerate() {
            let event = Recorded {
                id: EventId {
                    machine: MachineId::from_uuid(Uuid::from_u128(machine)),
                    sequence,
                },
                at: Hlc::new(millis, u16::try_from(counter).unwrap()),
                subject: None,
                payload: (*payload).to_owned(),
            };
            let Inserted::New(entry) = write.insert(&event, Continuity::Unbroken)? else {
                continue;
            };
            if let Some(read) = registers.read(payload) {
                rebuilds.fold(write.sql(), registers, entry, &read)?;
            }
        }
        rebuilds.finish(write.sql(), registers)
    })
    .unwrap()
}

fn registers(log: &Log) -> Vec<(i64, String, i64)> {
    log.connection()
        .prepare("SELECT scope, value, folds FROM registers ORDER BY scope")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn events_that_arrive_in_order_go_on_top_and_rebuild_nothing() {
    let (_directory, mut log) = open();
    let mut folds = Registers::default();
    own(&mut log, &mut folds, "1:a");

    let rebuilt = batch(&mut log, &mut folds, 9, 2_000_000, &["1:b", "2:y"]);

    assert_eq!(rebuilt.late, BTreeSet::new());
    assert_eq!(rebuilt.touched, BTreeSet::from([1, 2]));
    assert_eq!(folds.cleared, Vec::<i64>::new());
    assert_eq!(
        registers(&log),
        [(1, "b".to_owned(), 2), (2, "y".to_owned(), 1)]
    );
}

#[test]
fn a_late_event_rebuilds_only_its_scope_once_per_batch() {
    let (_directory, mut log) = open();
    let mut folds = Registers::default();
    own(&mut log, &mut folds, "1:a");
    own(&mut log, &mut folds, "2:x");
    batch(&mut log, &mut folds, 9, 2_000_000, &["1:b"]);

    let rebuilt = batch(
        &mut log,
        &mut folds,
        8,
        1_500_000,
        &["1:late", "unreadable", "1:later", "3:new"],
    );

    assert_eq!(rebuilt.late, BTreeSet::from([1]));
    assert_eq!(rebuilt.touched, BTreeSet::from([1, 3]));
    assert_eq!(folds.cleared, [1], "scope 1 rebuilt once, and nothing else");
    assert_eq!(
        registers(&log),
        [
            (1, "b".to_owned(), 4),
            (2, "x".to_owned(), 1),
            (3, "new".to_owned(), 1)
        ],
        "scope 1 folds a, late, later and b again, in log order"
    );
}
