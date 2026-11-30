//! The store: one SQLite database, one writer.

use std::path::{Path, PathBuf};

use concierge_core::{AccountChoice, AccountId, MachineId, TaskId};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use uuid::Uuid;

use crate::catalog::{self, CatalogEntry, CatalogKey};
use crate::error::StoreError;
use crate::hashes::{self, KnownHash};
use crate::keys::{self, SealedKey};
use crate::projection::{self, key};
use crate::reader::Reader;
use crate::removal;
use crate::replication::{self, TABLE};
use crate::schema;
use crate::scope::Entry;
use crate::seal;
use crate::streams::{self, Streams};
use concierge_event::codec::{StoredEvent, to_json};
use concierge_event::{Clock, Event, EventId, Hlc, Recorded, Replicated, SystemClock, subject};

mod accounts;
mod copy;
mod ingest;
mod left_over;
mod moves;
mod route;
mod scope_removal;
mod sealing;

pub use ingest::{Ingested, SharedEvent};
pub use left_over::TakenOver;
pub use moves::{Moved, Thing};

/// The meta keys the store itself uses.
pub(crate) const RESERVED_META: [&str; 2] = ["machine", "projections"];

/// The daemon's history database.
///
/// It owns the only connection that writes, so every change goes through
/// `&mut self` and one daemon task should own the `Store`. Reads go through
/// a [`Reader`], which has a connection of its own and can live on another
/// thread.
#[derive(Debug)]
pub struct Store {
    connection: Connection,
    path: PathBuf,
    /// This Machine's live streams, one per Account and one of This
    /// Machine only, with the number each one's next event gets.
    streams: Streams,
    clock: Box<dyn Clock + Send>,
    /// The latest reading in the log, from any Machine. One clock serves
    /// every stream.
    last: Hlc,
}

impl Store {
    /// Opens the database at `path`, creating it if it doesn't exist, and
    /// brings its schema up to date. The directory must exist already.
    ///
    /// The daemon keeps it at `$XDG_DATA_HOME/concierge/concierge.db` on
    /// Linux and `~/Library/Application Support/Concierge/concierge.db` on
    /// macOS.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite can't open or set up the file,
    /// and [`StoreError::NewerSchema`] when a newer Concierge wrote it.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_with_clock(path, SystemClock)
    }

    /// [`Store::open`], with the time read from `clock`.
    ///
    /// # Errors
    ///
    /// As [`Store::open`].
    pub fn open_with_clock(
        path: impl AsRef<Path>,
        clock: impl Clock + Send + 'static,
    ) -> Result<Self, StoreError> {
        Self::open_with_migration_guard(path, clock, || Ok(()))
    }

    /// Opens `path` using the system clock. Calls `before_migration` before
    /// applying pending migrations or rebuilding stale projections.
    ///
    /// # Errors
    ///
    /// As [`Self::open`], or [`StoreError::BeforeMigration`] if the guard fails.
    pub fn open_before_migration(
        path: impl AsRef<Path>,
        before_migration: impl FnOnce() -> Result<(), Box<dyn std::error::Error + Send + Sync>>,
    ) -> Result<Self, StoreError> {
        Self::open_with_migration_guard(path, SystemClock, before_migration)
    }

    /// Opens a history store at `path` using `clock` and checks
    /// `before_migration` once before migrations or rebuilding stale projections.
    ///
    /// # Errors
    ///
    /// As [`Self::open_before_migration`].
    fn open_with_migration_guard(
        path: impl AsRef<Path>,
        clock: impl Clock + Send + 'static,
        before_migration: impl FnOnce() -> Result<(), Box<dyn std::error::Error + Send + Sync>>,
    ) -> Result<Self, StoreError> {
        let path = path.as_ref().to_owned();
        let mut connection = Connection::open(&path)?;
        let mut guard = Some(before_migration);
        let mut guard_once = || guard.take().map_or(Ok(()), |guard| guard());
        schema::prepare(&mut connection, &mut guard_once)?;
        streams::ensure_local(&connection, ensemblr_log::machine_id(&connection)?)?;
        projection::rebuild_if_stale(&mut connection, guard_once)?;
        let last = ensemblr_log::latest(&connection)?;
        let streams = streams::load(&connection)?;
        Ok(Self {
            connection,
            path,
            streams,
            clock: Box::new(clock),
            last,
        })
    }

    /// The Machine id of the stream of This Machine only, which no server
    /// ever gets (ADR 0097). Until the daemon gives the store the Account it
    /// is signed in to ([`Store::adopt_stream`]), it is the id the store
    /// made up the first time it opened a new database (ADR 0011).
    #[must_use]
    pub const fn machine(&self) -> MachineId {
        self.streams.local
    }

    /// This Machine's live streams, by Machine id, with where each belongs:
    /// one per Account it is signed in to, and one of This Machine only.
    #[must_use]
    pub fn streams(&self) -> Vec<(MachineId, AccountChoice)> {
        self.streams.live.clone()
    }

    /// The live stream of `account`, if this Machine has one.
    #[must_use]
    pub fn stream_for(&self, account: AccountChoice) -> Option<MachineId> {
        self.streams.of(account)
    }

    /// Appends `event` to the log and folds it into the projections.
    ///
    /// # Errors
    ///
    /// As [`Store::append_all`].
    pub fn append(&mut self, event: Event) -> Result<Recorded, StoreError> {
        let mut recorded = self.append_all([event])?;
        recorded.pop().ok_or_else(|| StoreError::Corrupt {
            reason: "an appended event went missing".to_owned(),
        })
    }

    /// Appends `events`, in order, in one transaction: either all of them
    /// land or none do.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unwritable`] for an event that can't be written down,
    /// [`StoreError::SequenceExhausted`] when this Machine runs out of
    /// sequence numbers, and [`StoreError::Database`] when SQLite fails.
    pub fn append_all(
        &mut self,
        events: impl IntoIterator<Item = Event>,
    ) -> Result<Vec<Recorded>, StoreError> {
        self.append_with_meta(events, &[])
    }

    /// [`Store::append_all`], and sets each `(key, value)` in `meta` in the
    /// same transaction: if any event fails, no key is set either.
    ///
    /// Meta is machine-local state that has to stay in step with the log,
    /// such as the daemon's note of which schedule slot it last fired. It
    /// isn't an event, so it never replicates to another Machine and
    /// [`Store::rebuild_projections`] leaves it alone. An empty value
    /// removes the key.
    ///
    /// # Errors
    ///
    /// As [`Store::append_all`]. [`StoreError::Unwritable`] also for a key
    /// the store keeps for itself (`machine` and `projections`).
    pub fn append_with_meta(
        &mut self,
        events: impl IntoIterator<Item = Event>,
        meta: &[(&str, &str)],
    ) -> Result<Vec<Recorded>, StoreError> {
        self.write(None, events.into_iter().collect(), meta, None)
    }

    /// Appends `event`, one of the Task's invitations or removals, with the
    /// Task keys it carries sealed to other Accounts (ADR 0098), in one
    /// transaction. Sealing is random, so the keys are kept beside the event
    /// and sent from there every time it goes to the server
    /// ([`Reader::outgoing_after`]).
    ///
    /// # Errors
    ///
    /// As [`Store::append`].
    pub fn append_sealed(
        &mut self,
        event: Event,
        sealed: &[SealedKey],
    ) -> Result<Recorded, StoreError> {
        let mut recorded = self.write(None, vec![event], &[], Some(sealed))?;
        recorded.pop().ok_or_else(|| StoreError::Corrupt {
            reason: "an appended event went missing".to_owned(),
        })
    }

    /// [`Store::append_with_meta`], with `account` as where the things the
    /// events create live (ADR 0097):
    ///
    /// - A new Project, an Automation outside a Project and a Skill go in
    ///   `account`. An Automation in a Project goes where the Project is.
    /// - A new Task stays on This Machine only until its first message, so
    ///   switching its Account costs nothing. For a Task outside a Project,
    ///   when `account` is an Account, the store appends an
    ///   [`AccountPicked`](concierge_event::TaskEvent::AccountPicked) right
    ///   after its creation, which comes back among the recorded events.
    /// - Every other event goes where its thing lives, as with
    ///   [`Store::append_all`].
    ///
    /// # Errors
    ///
    /// As [`Store::append_with_meta`]. [`StoreError::Unwritable`] also when
    /// this Machine has no stream of `account`, or a thing the events
    /// create already lives in another Account.
    pub fn append_in(
        &mut self,
        account: AccountChoice,
        events: impl IntoIterator<Item = Event>,
        meta: &[(&str, &str)],
    ) -> Result<Vec<Recorded>, StoreError> {
        if self.streams.of(account).is_none() {
            return Err(route::not_signed_in(account));
        }
        let events = route::with_picks(account, events);
        self.write(Some(account), events, meta, None)
    }

    /// Appends `events`, each to the stream where its thing lives, and sets
    /// `meta`, in one transaction.
    fn write(
        &mut self,
        account: Option<AccountChoice>,
        events: Vec<Event>,
        meta: &[(&str, &str)],
        sealed: Option<&[SealedKey]>,
    ) -> Result<Vec<Recorded>, StoreError> {
        let count = events.len();
        if let Some((key, _)) = meta.iter().find(|(key, _)| RESERVED_META.contains(key)) {
            return Err(StoreError::Unwritable {
                reason: format!("the meta key {key:?} belongs to the store"),
            });
        }
        let now = self.clock.now_millis();
        let mut streams = self.streams.clone();
        let mut last = self.last;
        let mut recorded = Vec::new();

        let transaction = self.connection.transaction()?;
        for event in events {
            let at = last.tick(now);
            let sealed = sealed.filter(|_| recorded.len() + 1 == count);
            recorded.push(write_event(
                &transaction,
                &mut streams,
                at,
                event,
                account,
                sealed,
            )?);
            last = at;
        }
        for (key, value) in meta {
            if value.is_empty() {
                transaction.execute("DELETE FROM meta WHERE key = ?1", params![key])?;
            } else {
                transaction.execute(
                    "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                    params![key, value],
                )?;
            }
        }
        transaction.commit()?;

        self.last = last;
        self.streams = streams;
        Ok(recorded)
    }

    /// Writes each of `save` down in the catalog of Connectors, replacing
    /// the entry with the same key, and forgets each entry `remove` names,
    /// in one
    /// transaction. The catalog is this Machine's alone: nothing here goes
    /// in the log.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn update_catalog(
        &mut self,
        save: &[CatalogEntry],
        remove: &[CatalogKey],
    ) -> Result<(), StoreError> {
        self.in_transaction(|transaction| catalog::update(transaction, save, remove))
    }

    /// The value [`Store::append_with_meta`] last set for `key`, or `None`
    /// if none did.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        if RESERVED_META.contains(&key) {
            return Ok(None);
        }
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Every `(key, value)` [`Store::append_with_meta`] set whose key starts
    /// with `prefix`, by key.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn meta_with_prefix(&self, prefix: &str) -> Result<Vec<(String, String)>, StoreError> {
        let mut select = self.connection.prepare_cached(
            "SELECT key, value FROM meta WHERE substr(key, 1, length(?1)) = ?1 ORDER BY key",
        )?;
        let rows = select.query_map(params![prefix], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut entries = Vec::new();
        for row in rows {
            let (key, value): (String, String) = row?;
            if !RESERVED_META.contains(&key.as_str()) {
                entries.push((key, value));
            }
        }
        Ok(entries)
    }

    /// Empties every projection and replays the whole log into them. The
    /// result is the same as applying each event as it arrived. An event
    /// this version can't read stays in the log and is skipped.
    ///
    /// [`Store::open`] does this by itself when the projections were built
    /// by a version of the store that folds events differently.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and the projections stay
    /// as they were.
    pub fn rebuild_projections(&mut self) -> Result<(), StoreError> {
        self.in_transaction(projection::rebuild)
    }

    /// The highest sequence number held of each Machine's events, this
    /// Machine's own included, in Machine order. What a Machine holds of
    /// another's is an unbroken run from 1, so one number says all of it
    /// (ADR 0011, 0073).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn holds(&self) -> Result<Vec<(MachineId, u64)>, StoreError> {
        replication::holds(&self.connection)
    }

    /// The highest sequence number held of each Machine whose events came
    /// down through `account`, in Machine order: what its pull tells its
    /// server this Machine holds (ADR 0097). This Machine's own streams and
    /// the Machines of its other Accounts are never in it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn holds_for(&self, account: AccountId) -> Result<Vec<(MachineId, u64)>, StoreError> {
        replication::holds_for(&self.connection, account)
    }

    /// The sequence number of the last event of This Machine only's stream,
    /// 0 before the first. See [`Store::last_sequence`] for another stream.
    #[must_use]
    pub fn last_own_sequence(&self) -> u64 {
        self.last_sequence(self.streams.local)
    }

    /// The sequence number of the last event of the live stream `stream`,
    /// 0 before the first or for a Machine that isn't one of this Machine's
    /// live streams.
    #[must_use]
    pub fn last_sequence(&self, stream: MachineId) -> u64 {
        self.streams
            .next
            .get(&stream)
            .map_or(0, |next| next.saturating_sub(1))
    }

    /// The events of This Machine only's stream above `after`; see
    /// [`Store::stream_events_after`]. Before [`Store::adopt_stream`] that
    /// stream is the one a Machine signed in to one Account sends it.
    ///
    /// # Errors
    ///
    /// As [`Store::stream_events_after`].
    pub fn own_events_after(
        &self,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Replicated>, StoreError> {
        self.stream_events_after(self.streams.local, after, max_events, max_bytes)
    }

    /// The events of `stream` with a sequence number above `after`, in
    /// sequence order, for the daemon to send to the stream's Sync server:
    /// at most `max_events` (none for 0), and as many as fit in `max_bytes`
    /// of payload. An event bigger than `max_bytes` is still sent when it is
    /// the first, so a batch never stalls on one. Empty when there are none.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and
    /// [`StoreError::Corrupt`] for a row that doesn't read back.
    pub fn stream_events_after(
        &self,
        stream: MachineId,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Replicated>, StoreError> {
        replication::own_events_after(&self.connection, stream, after, max_events, max_bytes)
    }

    /// Removes `task` for good (ADR 0079, 0095), as the Sync server did: the
    /// payload of each of its events becomes the Task's tombstone, keeping
    /// the event's Machine, number and clock reading, so the Machine's run
    /// of numbers stays unbroken. The Task's rows leave every projection and
    /// search, and so do those of the Runs it started. Nothing else changes.
    ///
    /// Doing it again, or to a Task the log never held, changes nothing.
    /// What this Machine keeps outside the log, such as the hashes of the
    /// Task's Scratch, is the caller's to forget.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn remove_task(&mut self, task: TaskId) -> Result<(), StoreError> {
        self.in_transaction(|transaction| removal::remove(transaction, task))
    }

    /// Remembers what this Machine read of each file in `hashes`, replacing
    /// what it remembered of the same path. The cache is this Machine's
    /// alone: it never replicates, and
    /// [`Store::rebuild_projections`] leaves it alone.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn remember_hashes(&mut self, hashes: &[KnownHash]) -> Result<(), StoreError> {
        self.in_transaction(|transaction| hashes::remember(transaction, hashes))
    }

    /// Forgets what is remembered of `directory` and of every file under
    /// it, such as a Scratch whose Task was removed.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn forget_hashes_under(&mut self, directory: &Path) -> Result<(), StoreError> {
        self.in_transaction(|transaction| hashes::forget_under(transaction, directory))
    }

    /// Runs `work` in a transaction that commits when it succeeds and
    /// changes nothing when it fails.
    fn in_transaction(
        &mut self,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        work(&transaction)?;
        transaction.commit()?;
        Ok(())
    }

    /// A [`Reader`] on a connection of its own, for reading from another
    /// thread while this store writes.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite can't open the file again.
    pub fn reader(&self) -> Result<Reader, StoreError> {
        Reader::open(&self.path)
    }
}

/// Inserts one of this Machine's own event rows, with the key it is
/// encrypted with on its way to a server ([`seal`]), and returns its
/// position.
/// Writes `event`, read at `at`, into the stream where its thing lives, or
/// for one that creates a thing where `account` says, keeps `sealed` beside
/// it, and folds it. A local event sorts after everything in the log,
/// because the clock has seen all of it, so it never needs a rebuild.
fn write_event(
    transaction: &Transaction<'_>,
    streams: &mut Streams,
    at: Hlc,
    event: Event,
    account: Option<AccountChoice>,
    sealed: Option<&[SealedKey]>,
) -> Result<Recorded, StoreError> {
    let stored = StoredEvent::from_event(&event);
    let payload = to_json(&stored).map_err(|error| StoreError::Unwritable {
        reason: error.to_string(),
    })?;
    route::settle_if_starting(transaction, streams, &stored)?;
    let stream = route::stream(transaction, streams, &stored, account)?;
    let sequence = streams.take(stream)?;
    let number = i64::try_from(sequence).map_err(|_| StoreError::SequenceExhausted)?;
    let task = event.task().map(TaskId::uuid);
    let position = insert_event(
        transaction,
        stream,
        number,
        at,
        task.map(key),
        &payload,
        Some(&seal::of(transaction, &stored, task)?),
    )?;
    if let Some(sealed) = sealed {
        keys::keep_sealed(transaction, stream, number, sealed)?;
    }
    let entry = Entry {
        position,
        at,
        machine: stream.uuid(),
        sequence: number,
    };
    projection::fold(transaction, entry, &stored)?;
    Ok(Recorded {
        id: EventId {
            machine: stream,
            sequence,
        },
        at,
        event,
    })
}

pub(crate) fn insert_event(
    transaction: &Transaction<'_>,
    machine: MachineId,
    sequence: i64,
    at: Hlc,
    task: Option<[u8; 16]>,
    payload: &str,
    seal: Option<&str>,
) -> Result<i64, StoreError> {
    let event = ensemblr_event::Recorded {
        id: EventId {
            machine,
            sequence: u64::try_from(sequence).map_err(|_| StoreError::SequenceExhausted)?,
        },
        at,
        subject: task.map(|task| subject::task(TaskId::from_uuid(Uuid::from_bytes(task)))),
        payload,
    };
    Ok(TABLE.insert_own(transaction, &event, seal)?.position)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_with_a_prefix_lists_only_the_keys_that_start_with_it() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(directory.path().join("concierge.db")).unwrap();
        store
            .append_with_meta(
                [],
                &[
                    ("at-work:b", "2"),
                    ("at-work:a", "1"),
                    ("at-home:c", "3"),
                    ("at-work", "4"),
                ],
            )
            .unwrap();

        assert_eq!(
            store.meta_with_prefix("at-work:").unwrap(),
            [
                ("at-work:a".to_owned(), "1".to_owned()),
                ("at-work:b".to_owned(), "2".to_owned()),
            ]
        );
    }

    #[test]
    fn meta_with_a_prefix_never_lists_the_stores_own_keys() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(directory.path().join("concierge.db")).unwrap();

        assert_eq!(store.meta_with_prefix("").unwrap(), []);
    }
}
