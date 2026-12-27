//! Builders and a settable clock shared by the integration tests.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

pub(crate) mod accounts;
pub(crate) mod sharing;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, Folder, FolderMode, MachineId,
    Name, Project, ProjectId, Run, RunCause, RunId, RunMachines, SessionId, Task, TaskDefinition,
    TaskId, Trigger, TriggerKind,
};
use concierge_event::{Author, Clock, Event, Recorded, Replicated, TaskActivity};
use concierge_store::{Reader, Store, StoreError};
use rusqlite::Connection;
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
    store_at(1_700_000_000_000)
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

/// The user's message `text` in the `n`th Task.
pub(crate) fn message(n: u128, text: &str) -> Event {
    Event::Activity(TaskActivity::Message {
        task: task_id(n),
        author: Author::User,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

/// The id of the `n`th Automation.
pub(crate) fn automation_id(n: u128) -> AutomationId {
    AutomationId::from_uuid(Uuid::from_u128(0x300 + n))
}

/// The first Automation, started at login or wake on the Machine `home`.
pub(crate) fn automation(home: MachineId) -> Automation {
    let definition = TaskDefinition::new(
        "Summarise my inbox",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    Automation::new(
        automation_id(0),
        name("Inbox digest"),
        definition,
        Trigger::LoginOrWake,
        RunMachines::one(home),
    )
}

/// The Run of the first [`automation`] that is the first Task.
pub(crate) fn run() -> Run {
    Run::new(
        RunId::from_uuid(Uuid::from_u128(0x400)),
        automation_id(0),
        task_id(1),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    )
}

/// The first Project as `store` has it.
pub(crate) fn project_of(store: &Store) -> Project {
    store
        .reader()
        .unwrap()
        .project(project_id(1))
        .unwrap()
        .unwrap()
}

/// The first Task as `store` has it.
pub(crate) fn task_of(store: &Store) -> Task {
    store
        .reader()
        .unwrap()
        .task(task_id(1))
        .unwrap()
        .unwrap()
        .task
}

/// The whole history of the `n`th Task as `reader` pages it, newest page
/// first.
pub(crate) fn history(reader: &Reader, n: u128) -> Vec<Recorded> {
    let mut all = Vec::new();
    let mut before = None;
    loop {
        let page = reader.history(task_id(n), before, 7).unwrap();
        all.extend(page.entries);
        before = page.older;
        if before.is_none() {
            break all;
        }
    }
}

/// Takes what schemas 10 to 12 added back out of the database `connection`
/// has open.
pub(crate) fn drop_schemas_10_to_12(connection: &Connection) {
    connection
        .execute_batch(
            "ALTER TABLE events DROP COLUMN seal;
             ALTER TABLE tasks DROP COLUMN epoch;
             DROP TABLE sealed_keys;
             DROP TABLE task_keys;
             DROP TABLE pending_events;
             ALTER TABLE outputs DROP COLUMN machine;
             DROP TABLE event_scopes;
             DROP TABLE folders;
             DROP TABLE folder_places;
             DROP TABLE scratch_files;
             DROP TABLE session_parts;
             DROP TABLE project_files;
             DROP TABLE project_blobs;
             DROP TABLE file_hashes;
             DROP TABLE machine_accounts;
             DROP TABLE collaborators;
             ALTER TABLE tasks DROP COLUMN owner;
             ALTER TABLE tasks DROP COLUMN owner_email;
             ALTER TABLE deleted_tasks DROP COLUMN owner;
             ALTER TABLE tasks DROP COLUMN conversation_started;
             DROP TABLE skills;
             DROP TABLE streams;
             DROP TABLE sources;
             DROP TABLE homes;
             DROP TABLE home_arrivals;
             DROP TABLE picks;
             DROP TABLE removals;
             DROP TABLE forgetting;",
        )
        .unwrap();
}
