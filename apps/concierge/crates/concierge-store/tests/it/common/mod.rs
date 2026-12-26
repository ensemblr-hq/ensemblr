//! Builders and a settable clock shared by the integration tests.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Folder, FolderMode, MachineId, Name, Project, ProjectId,
    SessionId, Task, TaskId,
};
use concierge_event::{Clock, Replicated};
use concierge_store::{Store, StoreError};
use tempfile::TempDir;
use uuid::Uuid;

/// A clock the test sets by hand. Clones share the time.
#[derive(Debug, Clone, Default)]
pub(crate) struct TestClock(Arc<AtomicU64>);

impl TestClock {
    pub(crate) fn at(millis: u64) -> Self {
        Self(Arc::new(AtomicU64::new(millis)))
    }

    pub(crate) fn set(&self, millis: u64) {
        self.0.store(millis, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn now_millis(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// A fixed-seed xorshift: random enough to explore, and the same seed
/// always gives the same run, so a failure names the seed that repeats it.
#[derive(Debug, Clone)]
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn seeded(seed: u64) -> Self {
        // Zero is xorshift's one fixed point.
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number in `0..bound`.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(bound).unwrap()).unwrap()
    }

    pub(crate) fn chance(&mut self) -> bool {
        self.next() & 1 == 1
    }

    pub(crate) fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// A store in a fresh temporary directory. Keep the directory alive as long
/// as the store.
pub(crate) fn store() -> (TempDir, Store, TestClock) {
    let directory = tempfile::tempdir().unwrap();
    let clock = TestClock::at(1_700_000_000_000);
    let store =
        Store::open_with_clock(directory.path().join("concierge.db"), clock.clone()).unwrap();
    (directory, store, clock)
}

/// A store in a fresh temporary directory whose clock reads `millis`: one
/// Machine of several that write to one another.
pub(crate) fn store_at(millis: u64) -> (TempDir, Store, TestClock) {
    let directory = tempfile::tempdir().unwrap();
    let clock = TestClock::at(millis);
    let store =
        Store::open_with_clock(directory.path().join("concierge.db"), clock.clone()).unwrap();
    (directory, store, clock)
}

/// Hands `to` the events of `from` it doesn't hold yet, as the Sync server would.
/// Returns what `to` took in.
pub(crate) fn deliver(from: &Store, to: &mut Store) -> concierge_store::Ingested {
    let held = to
        .holds()
        .unwrap()
        .into_iter()
        .find_map(|(machine, sequence)| (machine == from.machine()).then_some(sequence))
        .unwrap_or(0);
    let events = own_after(from, held, usize::MAX, usize::MAX).unwrap();
    to.ingest(events).unwrap()
}

pub(crate) fn task_id(n: u128) -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(n))
}

pub(crate) fn project_id(n: u128) -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(0x100 + n))
}

pub(crate) fn task(n: u128) -> Task {
    Task::new(
        task_id(n),
        SessionId::from_uuid(Uuid::from_u128(0x200 + n)),
        Access::new(AccessLevel::FolderAccess),
        ApprovalMode::Ask,
    )
}

pub(crate) fn project(n: u128, name: &str) -> Project {
    Project::new(project_id(n), self::name(name))
}

pub(crate) fn name(name: &str) -> Name {
    Name::new(name).unwrap()
}

pub(crate) fn folder(path: &str) -> Folder {
    Folder::new(path).unwrap()
}

/// Read only or read and write, at random.
pub(crate) fn folder_mode(rng: &mut Rng) -> FolderMode {
    FolderMode::read_only_if(rng.chance())
}

/// This Machine only's events of `store` above `after`, at most `max_events`
/// that fit in `max_bytes`. Returns them.
pub(crate) fn own_after(
    store: &Store,
    after: u64,
    max_events: usize,
    max_bytes: usize,
) -> Result<Vec<Replicated>, StoreError> {
    store
        .reader()?
        .own_events_after(after, max_events, max_bytes)
}

/// The events of `store`'s `stream` above `after`, at most `max_events` that
/// fit in `max_bytes`. Returns them.
pub(crate) fn stream_after(
    store: &Store,
    stream: MachineId,
    after: u64,
    max_events: usize,
    max_bytes: usize,
) -> Result<Vec<Replicated>, StoreError> {
    let outgoing = store
        .reader()?
        .outgoing_after(stream, after, max_events, max_bytes)?;
    Ok(outgoing
        .into_iter()
        .map(|outgoing| outgoing.event)
        .collect())
}
