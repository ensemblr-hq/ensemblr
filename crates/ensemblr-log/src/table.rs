//! An app's `events` table: how it keeps subjects, and the statements that
//! write and read it.

use ensemblr_base::MachineId;
use ensemblr_event::{EventId, Hlc, Recorded, Subject, SubjectKind};
use rusqlite::types::Value;
use rusqlite::{Connection, Row, Transaction, params, params_from_iter};
use uuid::Uuid;

use crate::error::{LogError, corrupt};
use crate::rows::{is_new, sequence, sequence_to_sql};

/// How an app's `events` table keeps an event's subject. The log's own
/// columns, `position`, `machine`, `sequence`, `hlc`, `payload` and `seal`,
/// are the same in every table.
#[derive(Debug, Clone, Copy)]
pub enum Subjects {
    /// `subject_kind TEXT` and `subject BLOB`, as [`LOG_V1`](crate::LOG_V1)
    /// makes them, for subjects of each kind in `known`. A kind outside it
    /// can't be written, and reads back as [`LogError::Corrupt`].
    Tagged {
        /// The kinds the app knows.
        known: &'static [SubjectKind],
    },
    /// One BLOB column, `NULL` for an event about nothing, holding the id
    /// of subjects that are all of one kind. A subject of another kind can't
    /// be written.
    Single {
        /// The column's name: lowercase ASCII letters and `_`.
        column: &'static str,
        /// The kind of every subject in it.
        kind: SubjectKind,
    },
}

/// Where an event sits: its row on this Machine, and the clock reading,
/// Machine and sequence number every Machine orders it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Its row in `events`.
    pub position: i64,
    /// When it was written.
    pub at: Hlc,
    /// The Machine that wrote it.
    pub machine: Uuid,
    /// Its number among that Machine's events.
    pub sequence: i64,
}

/// What became of another Machine's event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inserted {
    /// The log didn't hold it, and does now.
    New(Entry),
    /// The log held it already, with the same payload.
    Held,
}

/// Whether another Machine's events must follow on from what the log holds
/// of that Machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Continuity {
    /// Each must be one past the highest held: the Machine's events reach
    /// this log whole.
    Unbroken,
    /// They come with gaps, since this log is sent only some of them.
    Gaps,
}

/// An app's `events` table, with its statements built once.
#[derive(Debug, Clone)]
pub struct Table {
    subjects: Subjects,
    insert: String,
    select: String,
}

impl Table {
    /// The table that keeps subjects as `subjects` says.
    ///
    /// # Panics
    ///
    /// When a [`Subjects::Single`] column isn't lowercase ASCII letters and
    /// `_`, which an app gets wrong once, on its first open.
    #[must_use]
    pub fn new(subjects: Subjects) -> Self {
        let (insert, columns) = match subjects {
            Subjects::Tagged { .. } => (
                "INSERT INTO events (machine, sequence, hlc, subject_kind, subject, payload, seal)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
                    .to_owned(),
                "subject_kind, subject".to_owned(),
            ),
            Subjects::Single { column, .. } => {
                assert!(
                    !column.is_empty()
                        && column
                            .bytes()
                            .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
                    "{column:?} isn't a plain column name"
                );
                (
                    format!(
                        "INSERT INTO events (machine, sequence, hlc, {column}, payload, seal)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
                    ),
                    format!("NULL, {column}"),
                )
            }
        };
        Self {
            subjects,
            insert,
            select: format!("SELECT machine, sequence, hlc, {columns}, payload FROM events"),
        }
    }

    /// One of this Machine's own events, with the key it is sealed with on
    /// its way to a server (ADR 0098), if any.
    ///
    /// # Errors
    ///
    /// [`LogError::Unwritable`] for a subject this table has no place for,
    /// [`LogError::SequenceExhausted`] for a sequence number past
    /// `i64::MAX`, and [`LogError::Database`] when SQLite fails, as it does
    /// for an id the log holds already.
    pub fn insert_own<P: AsRef<str>>(
        &self,
        transaction: &Transaction<'_>,
        event: &Recorded<P>,
        seal: Option<&str>,
    ) -> Result<Entry, LogError> {
        if let Some(subject) = event.subject
            && !self.keeps(subject.kind)
        {
            return Err(LogError::Unwritable {
                reason: format!("this log keeps no subject of kind {}", subject.kind),
            });
        }
        let number = i64::try_from(event.id.sequence).map_err(|_| LogError::SequenceExhausted)?;
        let machine = event.id.machine.uuid().into_bytes();
        let at = event.at.to_packed();
        let id = event.subject.map(|subject| subject.id.into_bytes());
        let payload = event.payload.as_ref();
        let mut insert = transaction.prepare_cached(&self.insert)?;
        let position = match self.subjects {
            Subjects::Tagged { .. } => {
                let kind = event.subject.map(|subject| subject.kind.as_str());
                insert.insert(params![machine, number, at, kind, id, payload, seal])?
            }
            Subjects::Single { .. } => {
                insert.insert(params![machine, number, at, id, payload, seal])?
            }
        };
        Ok(Entry {
            position,
            at: event.at,
            machine: event.id.machine.uuid(),
            sequence: number,
        })
    }

    /// Inserts another Machine's `event`, which [`is_new`] said the log
    /// lacks, with its payload as it is, and moves `last` past its clock
    /// reading, so what this Machine writes next sorts after it.
    ///
    /// # Errors
    ///
    /// As [`Table::insert_own`].
    pub fn insert_new<P: AsRef<str>>(
        &self,
        transaction: &Transaction<'_>,
        last: &mut Hlc,
        now_millis: u64,
        event: &Recorded<P>,
    ) -> Result<Entry, LogError> {
        let entry = self.insert_own(transaction, event, None)?;
        *last = last.observe(event.at, now_millis);
        Ok(entry)
    }

    /// [`is_new`] then [`Table::insert_new`], for a caller with nothing to
    /// decide in between.
    ///
    /// # Errors
    ///
    /// As [`is_new`] and [`Table::insert_new`].
    pub fn insert_foreign<P: AsRef<str>>(
        &self,
        transaction: &Transaction<'_>,
        last: &mut Hlc,
        now_millis: u64,
        event: &Recorded<P>,
        continuity: Continuity,
    ) -> Result<Inserted, LogError> {
        if !is_new(transaction, event, continuity)? {
            return Ok(Inserted::Held);
        }
        self.insert_new(transaction, last, now_millis, event)
            .map(Inserted::New)
    }

    /// `stream`'s events with a sequence number above `after`, in sequence
    /// order, for sending to a server: at most `max_events` (none for 0), and
    /// as many as fit in `max_bytes` of payload. An event bigger than
    /// `max_bytes` is still sent when it is the first, so a batch never
    /// stalls on one.
    ///
    /// # Errors
    ///
    /// [`LogError::Corrupt`] for a row that doesn't read back, and
    /// [`LogError::Database`] when SQLite fails.
    pub fn events_after(
        &self,
        connection: &Connection,
        stream: MachineId,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Recorded<String>>, LogError> {
        if max_events == 0 {
            return Ok(Vec::new());
        }
        let sql = format!(
            "{} WHERE machine = ?1 AND sequence > ?2 ORDER BY sequence LIMIT ?3",
            self.select
        );
        let mut statement = connection.prepare_cached(&sql)?;
        let mut rows = statement.query(params![
            stream.uuid().into_bytes(),
            sequence_to_sql(after),
            limit(max_events)
        ])?;
        let mut events = Vec::new();
        let mut bytes = 0_usize;
        while let Some(row) = rows.next()? {
            let event = self.read(row)?;
            bytes = bytes.saturating_add(event.payload.len());
            if !events.is_empty() && bytes > max_bytes {
                break;
            }
            events.push(event);
        }
        Ok(events)
    }

    /// `subject`'s events in log order, `(hlc, machine, sequence)`: those
    /// after `after` if it is given, and at most `limit`.
    ///
    /// # Errors
    ///
    /// As [`Table::events_after`].
    pub fn subject_events(
        &self,
        connection: &Connection,
        subject: Subject,
        after: Option<(Hlc, EventId)>,
        limit: usize,
    ) -> Result<Vec<Recorded<String>>, LogError> {
        if !self.keeps(subject.kind) {
            return Ok(Vec::new());
        }
        let id = Value::from(subject.id.into_bytes().to_vec());
        match self.subjects {
            Subjects::Tagged { .. } => self.ordered(
                connection,
                "subject_kind = ?1 AND subject = ?2",
                vec![Value::from(subject.kind.as_str().to_owned()), id],
                after,
                limit,
            ),
            Subjects::Single { column, .. } => self.ordered(
                connection,
                &format!("{column} = ?1"),
                vec![id],
                after,
                limit,
            ),
        }
    }

    /// Every event about a subject of `kind`, in log order, after `after` if
    /// it is given, and at most `limit`: what an app folds its state of
    /// that kind from.
    ///
    /// # Errors
    ///
    /// As [`Table::events_after`].
    pub fn kind_events(
        &self,
        connection: &Connection,
        kind: SubjectKind,
        after: Option<(Hlc, EventId)>,
        limit: usize,
    ) -> Result<Vec<Recorded<String>>, LogError> {
        if !self.keeps(kind) {
            return Ok(Vec::new());
        }
        match self.subjects {
            Subjects::Tagged { .. } => self.ordered(
                connection,
                "subject_kind = ?1",
                vec![Value::from(kind.as_str().to_owned())],
                after,
                limit,
            ),
            Subjects::Single { column, .. } => self.ordered(
                connection,
                &format!("{column} IS NOT NULL"),
                Vec::new(),
                after,
                limit,
            ),
        }
    }

    /// Whether this table has a place for subjects of `kind`.
    fn keeps(&self, kind: SubjectKind) -> bool {
        match self.subjects {
            Subjects::Tagged { known } => known.contains(&kind),
            Subjects::Single { kind: held, .. } => held == kind,
        }
    }

    /// The events `filter` picks, with `values` for its first parameters,
    /// in log order after `after`, at most `limit`.
    fn ordered(
        &self,
        connection: &Connection,
        filter: &str,
        mut values: Vec<Value>,
        after: Option<(Hlc, EventId)>,
        limit: usize,
    ) -> Result<Vec<Recorded<String>>, LogError> {
        let next = values.len() + 1;
        let sql = format!(
            "{} WHERE {filter} AND (hlc, machine, sequence) > (?{next}, ?{}, ?{})
             ORDER BY hlc, machine, sequence LIMIT ?{}",
            self.select,
            next + 1,
            next + 2,
            next + 3
        );
        // Without a cursor, a reading before every event's.
        let (at, machine, number) = after.map_or((-1, Vec::new(), 0), |(at, id)| {
            (
                at.to_packed(),
                id.machine.uuid().into_bytes().to_vec(),
                sequence_to_sql(id.sequence),
            )
        });
        values.extend([
            Value::from(at),
            Value::from(machine),
            Value::from(number),
            Value::from(self::limit(limit)),
        ]);
        let mut statement = connection.prepare_cached(&sql)?;
        let mut rows = statement.query(params_from_iter(values))?;
        let mut events = Vec::new();
        while let Some(row) = rows.next()? {
            events.push(self.read(row)?);
        }
        Ok(events)
    }

    /// The event in a row of the `select` statement's columns.
    fn read(&self, row: &Row<'_>) -> Result<Recorded<String>, LogError> {
        let id = EventId {
            machine: MachineId::from_uuid(Uuid::from_bytes(row.get(0)?)),
            sequence: sequence(row.get(1)?)?,
        };
        let packed: i64 = row.get(2)?;
        let at = Hlc::from_packed(packed)
            .ok_or_else(|| corrupt(format!("negative clock reading {packed}")))?;
        let subject = match row.get::<_, Option<[u8; 16]>>(4)? {
            None => None,
            Some(subject) => Some(Subject {
                kind: self.kind_of(id, row)?,
                id: Uuid::from_bytes(subject),
            }),
        };
        Ok(Recorded {
            id,
            at,
            subject,
            payload: row.get(5)?,
        })
    }

    /// The kind of the subject of the event `id` in `row`.
    fn kind_of(&self, id: EventId, row: &Row<'_>) -> Result<SubjectKind, LogError> {
        match self.subjects {
            Subjects::Single { kind, .. } => Ok(kind),
            Subjects::Tagged { known } => {
                let text: String = row.get(3)?;
                // shortcut: a kind from a newer version is damage until phase 16 says otherwise.
                SubjectKind::find(&text, known).ok_or_else(|| {
                    corrupt(format!(
                        "event {id} is about a {text:?}, which this log doesn't know"
                    ))
                })
            }
        }
    }
}

/// `limit` as SQL's `LIMIT`.
fn limit(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}
