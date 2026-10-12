//! The store: one SQLite database, one writer.

use std::path::{Path, PathBuf};

use concierge_core::MachineId;
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::catalog::{self, CatalogEntry, CatalogKey};
use crate::codec::{StoredEvent, to_json};
use crate::error::StoreError;
use crate::event::{Event, EventId, Recorded};
use crate::hlc::{Clock, Hlc, SystemClock};
use crate::projection::{self, hlc, key};
use crate::reader::Reader;
use crate::schema;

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
                let position = insert.insert(params![
                    key(machine.uuid()),
                    i64::try_from(sequence).map_err(|_| StoreError::SequenceExhausted)?,
                    at.to_sql(),
                    event.task().map(|task| key(task.uuid())),
                    payload,
                ])?;
                projection::apply(&transaction, position, at, machine.uuid(), &stored)?;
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
        let transaction = self.connection.transaction()?;
        catalog::update(&transaction, save, remove)?;
        transaction.commit()?;
        Ok(())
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
        let transaction = self.connection.transaction()?;
        projection::rebuild(&transaction)?;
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
