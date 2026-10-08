//! The store: one SQLite database, one writer.

use std::path::Path;

use concierge_core::{Automation, AutomationId, MachineId, Output, Project, Run, TaskId};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::codec::{StoredEvent, to_json};
use crate::error::StoreError;
use crate::event::{Event, EventId, Recorded};
use crate::hlc::{Clock, Hlc, SystemClock};
use crate::projection::{self, hlc, key};
use crate::query::{self, Cursor, HistoryPage, SearchHit, TaskSummary};
use crate::schema;

/// The daemon's history database.
///
/// It owns the only connection that writes, so every change goes through
/// `&mut self` and one daemon task should own the `Store`. Reads take
/// `&self`.
#[derive(Debug)]
pub struct Store {
    connection: Connection,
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
    /// On Linux the daemon keeps it at
    /// `$XDG_DATA_HOME/concierge/concierge.db`.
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
        let mut connection = Connection::open(path)?;
        schema::prepare(&mut connection)?;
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
                projection::apply(&transaction, position, at, &stored)?;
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
        transaction.commit()?;

        self.last = last;
        self.next_sequence = sequence;
        Ok(recorded)
    }

    /// Empties every projection and replays the whole log into them. The
    /// result is the same as applying each event as it arrived.
    ///
    /// # Errors
    ///
    /// [`StoreError::Corrupt`] for an event that doesn't read back, and
    /// [`StoreError::Database`] when SQLite fails. Either way the
    /// projections stay as they were.
    pub fn rebuild_projections(&mut self) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        projection::rebuild(&transaction)?;
        transaction.commit()?;
        Ok(())
    }

    /// Every Project, by name.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn projects(&self) -> Result<Vec<Project>, StoreError> {
        query::projects(&self.connection)
    }

    /// Every Task, the most recently active first.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn tasks(&self) -> Result<Vec<TaskSummary>, StoreError> {
        query::tasks(&self.connection)
    }

    /// The Task `task`, or `None` if the store doesn't know it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn task(&self, task: TaskId) -> Result<Option<TaskSummary>, StoreError> {
        query::task(&self.connection, task)
    }

    /// Every Automation, by name.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn automations(&self) -> Result<Vec<Automation>, StoreError> {
        query::automations(&self.connection)
    }

    /// The Runs of `automation`, newest first. They stay after the
    /// Automation is deleted.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn runs(&self, automation: AutomationId) -> Result<Vec<Run>, StoreError> {
        query::runs(&self.connection, automation)
    }

    /// The Outputs of `task`, by path.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn outputs(&self, task: TaskId) -> Result<Vec<Output>, StoreError> {
        query::outputs(&self.connection, task)
    }

    /// A page of `task`'s history, newest first: up to `limit` events
    /// (at most [`MAX_PAGE`](crate::MAX_PAGE)) from just before `before`,
    /// or from the newest when `before` is `None`.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn history(
        &self,
        task: TaskId,
        before: Option<Cursor>,
        limit: usize,
    ) -> Result<HistoryPage, StoreError> {
        query::history(&self.connection, task, before, limit)
    }

    /// The messages and tool output that contain every word of `query`,
    /// best match first, up to `limit` of them (at most
    /// [`MAX_PAGE`](crate::MAX_PAGE)). The last word also matches longer
    /// words it starts, so results come while the user types.
    ///
    /// Only the 2,000 most recent matches are ranked, which keeps a search
    /// for a common word fast. A rarer query is ranked over all of history.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, StoreError> {
        query::search(&self.connection, query, limit)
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
