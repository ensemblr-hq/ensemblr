//! The store: one SQLite database, one writer.

use std::path::{Path, PathBuf};

use concierge_core::{MachineId, TaskId};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use uuid::Uuid;

use crate::catalog::{self, CatalogEntry, CatalogKey};
use crate::error::StoreError;
use crate::hashes::{self, KnownHash};
use crate::projection::{self, hlc, key};
use crate::reader::Reader;
use crate::removal;
use crate::replication;
use crate::schema;
use crate::scope::Entry;
use concierge_event::codec::{StoredEvent, to_json};
use concierge_event::{Clock, Event, EventId, Hlc, Recorded, Replicated, SystemClock};

mod ingest;

pub use ingest::{Ingested, SharedEvent};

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
    machine: MachineId,
    clock: Box<dyn Clock + Send>,
    /// The latest reading in the log, from any Machine.
    last: Hlc,
    /// The sequence number this Machine's next event gets.
    next_sequence: u64,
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
        let path = path.as_ref().to_owned();
        let mut connection = Connection::open(&path)?;
        schema::prepare(&mut connection)?;
        projection::rebuild_if_stale(&mut connection)?;
        let machine = machine(&connection)?;
        let last = connection
            .query_row("SELECT max(hlc) FROM events", [], |row| {
                row.get::<_, Option<i64>>(0)
            })?
            .map(hlc)
            .transpose()?
            .unwrap_or(Hlc::ZERO);
        let written: Option<i64> = connection.query_row(
            "SELECT max(sequence) FROM events WHERE machine = ?1",
            params![key(machine.uuid())],
            |row| row.get(0),
        )?;
        let next_sequence = match written {
            None => 1,
            Some(sequence) => u64::try_from(sequence)
                .ok()
                .and_then(|sequence| sequence.checked_add(1))
                .ok_or(StoreError::SequenceExhausted)?,
        };
        Ok(Self {
            connection,
            path,
            machine,
            clock: Box::new(clock),
            last,
            next_sequence,
        })
    }

    /// The Machine this database belongs to. The store makes the id up the
    /// first time it opens a new database (ADR 0011).
    #[must_use]
    pub const fn machine(&self) -> MachineId {
        self.machine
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
        if let Some((key, _)) = meta.iter().find(|(key, _)| RESERVED_META.contains(key)) {
            return Err(StoreError::Unwritable {
                reason: format!("the meta key {key:?} belongs to the store"),
            });
        }
        let now = self.clock.now_millis();
        let machine = self.machine;
        let mut last = self.last;
        let mut sequence = self.next_sequence;
        let mut recorded = Vec::new();

        let transaction = self.connection.transaction()?;
        {
            let mut insert = transaction.prepare_cached(
                "INSERT INTO events (machine, sequence, hlc, task, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for event in events {
                let at = last.tick(now);
                let stored = StoredEvent::from_event(&event);
                let payload = to_json(&stored).map_err(|error| StoreError::Unwritable {
                    reason: error.to_string(),
                })?;
                let number = i64::try_from(sequence).map_err(|_| StoreError::SequenceExhausted)?;
                let position = insert.insert(params![
                    key(machine.uuid()),
                    number,
                    at.to_packed(),
                    event.task().map(|task| key(task.uuid())),
                    payload,
                ])?;
                // A local event sorts after everything in the log, because
                // the clock has seen all of it, so it never needs a rebuild.
                let entry = Entry {
                    position,
                    at,
                    machine: machine.uuid(),
                    sequence: number,
                };
                projection::fold(&transaction, entry, &stored)?;
                recorded.push(Recorded {
                    id: EventId { machine, sequence },
                    at,
                    event,
                });
                last = at;
                sequence = sequence
                    .checked_add(1)
                    .ok_or(StoreError::SequenceExhausted)?;
            }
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
        self.next_sequence = sequence;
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

    /// The sequence number of the last event this Machine wrote, 0 before
    /// the first.
    #[must_use]
    pub const fn last_own_sequence(&self) -> u64 {
        self.next_sequence.saturating_sub(1)
    }

    /// This Machine's own events with a sequence number above `after`, in
    /// sequence order, for the daemon to send to the Sync server: at most
    /// `max_events` (none for 0), and as many as fit in `max_bytes` of
    /// payload. An event bigger than `max_bytes` is still sent when it is the
    /// first, so a batch never stalls on one. Empty when there are none.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and
    /// [`StoreError::Corrupt`] for a row that doesn't read back.
    pub fn own_events_after(
        &self,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Replicated>, StoreError> {
        replication::own_events_after(&self.connection, self.machine, after, max_events, max_bytes)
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
        Reader::open(&self.path, self.machine)
    }
}

/// This database's Machine id, made up and saved the first time.
fn machine(connection: &Connection) -> Result<MachineId, StoreError> {
    let saved: Option<String> = connection
        .query_row("SELECT value FROM meta WHERE key = 'machine'", [], |row| {
            row.get(0)
        })
        .optional()?;
    if let Some(saved) = saved {
        return saved
            .parse()
            .map_err(|error: concierge_core::ParseIdError| StoreError::Corrupt {
                reason: error.to_string(),
            });
    }
    let machine = MachineId::from_uuid(Uuid::new_v4());
    connection.execute(
        "INSERT INTO meta (key, value) VALUES ('machine', ?1)",
        params![machine.to_string()],
    )?;
    Ok(machine)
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
