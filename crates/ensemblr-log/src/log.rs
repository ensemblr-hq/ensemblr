//! A log that owns its database, for an app that starts on this crate.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use ensemblr_base::MachineId;
use ensemblr_event::{Clock, EventId, Hlc, Recorded, Subject};
use rusqlite::{Connection, Transaction};

use crate::error::LogError;
use crate::rows::{is_new, last_sequence, latest};
use crate::schema::{machine_id, migrate};
use crate::table::{Continuity, Entry, Inserted, Subjects, Table};

/// New events, in the batches their writes committed in.
pub type Batch = Arc<[Recorded<String>]>;

/// The log in one SQLite database, which it owns, with the app's own tables
/// beside it. It numbers this Machine's events 1, 2, 3 with no gaps and
/// stamps them from its clock (ADR 0011), and tells subscribers about every
/// event a write adds.
///
/// It owns the only connection that writes, so every change goes through
/// `&mut self`; readers open connections of their own.
#[derive(Debug)]
pub struct Log {
    connection: Connection,
    table: Table,
    machine: MachineId,
    clock: Box<dyn Clock + Send>,
    /// The latest reading in the log, from any Machine.
    last: Hlc,
    /// The sequence number this Machine's next event gets.
    next: u64,
    subscribers: Vec<Sender<Batch>>,
}

impl Log {
    /// Opens the database at `path`, creating it if it doesn't exist, and
    /// brings it up to date with `migrations` ([`migrate`]): the app's list,
    /// which starts with [`LOG_V1`](crate::LOG_V1) and holds the app's own
    /// tables too. `subjects` says how its `events` table keeps subjects.
    ///
    /// # Errors
    ///
    /// As [`migrate`] and [`machine_id`].
    pub fn open(
        path: impl AsRef<Path>,
        migrations: &[&str],
        subjects: Subjects,
        clock: impl Clock + Send + 'static,
    ) -> Result<Self, LogError> {
        let mut connection = Connection::open(path)?;
        migrate(&mut connection, migrations)?;
        let machine = machine_id(&connection)?;
        let next = last_sequence(&connection, machine)?
            .checked_add(1)
            .ok_or(LogError::SequenceExhausted)?;
        Ok(Self {
            last: latest(&connection)?,
            table: Table::new(subjects),
            machine,
            clock: Box::new(clock),
            next,
            subscribers: Vec::new(),
            connection,
        })
    }

    /// This database's Machine id, under which its own events are numbered.
    #[must_use]
    pub const fn machine(&self) -> MachineId {
        self.machine
    }

    /// The connection, for reading the log and the app's tables.
    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }

    /// The `events` table, for reading it through [`Log::connection`].
    #[must_use]
    pub const fn table(&self) -> &Table {
        &self.table
    }

    /// Runs `work` in one transaction. When it succeeds the transaction
    /// commits, the clock and the numbering move on, and every subscriber
    /// gets the events `work` added, in order. When it fails nothing
    /// changes, in the database or here.
    ///
    /// # Errors
    ///
    /// What `work` fails with, and [`LogError::Database`] when SQLite fails.
    pub fn write<T, E: From<LogError>>(
        &mut self,
        work: impl FnOnce(&mut Write<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        let transaction = self.connection.transaction().map_err(LogError::from)?;
        let mut write = Write {
            transaction,
            table: &self.table,
            machine: self.machine,
            now: self.clock.now_millis(),
            last: self.last,
            next: self.next,
            added: Vec::new(),
        };
        let value = work(&mut write)?;
        let Write {
            transaction,
            last,
            next,
            added,
            ..
        } = write;
        transaction.commit().map_err(LogError::from)?;
        self.last = last;
        self.next = next;
        if !added.is_empty() {
            let batch: Batch = added.into();
            self.subscribers
                .retain(|subscriber| subscriber.send(Arc::clone(&batch)).is_ok());
        }
        Ok(value)
    }

    /// New events from now on, in batches, as each write commits. A
    /// subscriber whose receiver is dropped is forgotten.
    pub fn subscribe(&mut self) -> Receiver<Batch> {
        let (sender, receiver) = channel();
        self.subscribers.push(sender);
        receiver
    }
}

/// One write to a [`Log`], in its transaction.
#[derive(Debug)]
pub struct Write<'a> {
    transaction: Transaction<'a>,
    table: &'a Table,
    machine: MachineId,
    now: u64,
    last: Hlc,
    next: u64,
    added: Vec<Recorded<String>>,
}

impl Write<'_> {
    /// The transaction, for the app's own tables: what it writes there
    /// commits with the events, or not at all.
    #[must_use]
    pub const fn sql(&self) -> &Transaction<'_> {
        &self.transaction
    }

    /// Appends `payload` as this Machine's next event, about `subject`,
    /// with the key it is sealed with on its way to a server, if any. It is
    /// stamped after everything in the log.
    ///
    /// # Errors
    ///
    /// As [`Table::insert_own`].
    pub fn append(
        &mut self,
        subject: Option<Subject>,
        payload: &str,
        seal: Option<&str>,
    ) -> Result<(Recorded<String>, Entry), LogError> {
        let event = Recorded {
            id: EventId {
                machine: self.machine,
                sequence: self.next,
            },
            at: self.last.tick(self.now),
            subject,
            payload: payload.to_owned(),
        };
        let entry = self.table.insert_own(&self.transaction, &event, seal)?;
        self.last = event.at;
        self.next = self
            .next
            .checked_add(1)
            .ok_or(LogError::SequenceExhausted)?;
        self.added.push(event.clone());
        Ok((event, entry))
    }

    /// Takes in another Machine's `event`, unless the log already holds it.
    ///
    /// # Errors
    ///
    /// As [`is_new`] and [`Table::insert_new`].
    pub fn insert(
        &mut self,
        event: &Recorded<String>,
        continuity: Continuity,
    ) -> Result<Inserted, LogError> {
        if !is_new(&self.transaction, event, continuity)? {
            return Ok(Inserted::Held);
        }
        let entry = self
            .table
            .insert_new(&self.transaction, &mut self.last, self.now, event)?;
        if event.id.machine == self.machine {
            // One of this Machine's own, restored from elsewhere: number on from it.
            self.next = self.next.max(event.id.sequence.saturating_add(1));
        }
        self.added.push(event.clone());
        Ok(Inserted::New(entry))
    }
}
