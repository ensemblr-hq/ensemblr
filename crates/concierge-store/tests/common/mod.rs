//! Builders and a settable clock shared by the integration tests.

#![allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, ClaudeSessionId, Folder, Name, Project, ProjectId, Task,
    TaskId,
};
use concierge_store::{Clock, Store};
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

pub(crate) fn task_id(n: u128) -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(n))
}

pub(crate) fn project_id(n: u128) -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(0x100 + n))
}

pub(crate) fn task(n: u128) -> Task {
    Task::new(
        task_id(n),
        ClaudeSessionId::from_uuid(Uuid::from_u128(0x200 + n)),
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
