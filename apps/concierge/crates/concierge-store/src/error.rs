//! What can go wrong in the store.

use std::error::Error;
use std::fmt;

use concierge_event::{Corrupt, EventId};
use ensemblr_log::LogError;

/// A store operation that failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum StoreError {
    /// The caller refused a pending schema migration or projection rebuild.
    BeforeMigration(Box<dyn Error + Send + Sync>),
    /// SQLite failed: the file can't be opened, the disk is full, another
    /// process holds the write lock, and so on.
    Database(DatabaseError),
    /// The database holds something that doesn't read back: data written
    /// by hand, or damaged on disk.
    Corrupt {
        /// What didn't read back.
        reason: String,
    },
    /// The database was written by a newer Concierge, whose schema this
    /// version doesn't know.
    NewerSchema {
        /// The schema version in the file.
        found: i64,
        /// The newest schema version this build knows.
        supported: i64,
    },
    /// An event that can't be written down, such as a Folder whose path
    /// isn't valid UTF-8.
    Unwritable {
        /// Why it can't be written.
        reason: String,
    },
    /// This Machine has written so many events that the next sequence
    /// number doesn't fit in the database.
    SequenceExhausted,
    /// An event from another Machine has an id the log already holds, with
    /// other content. Ids are never reused, so the Machine was restored
    /// from an old backup, or two Machines share an id (ADR 0011, 0073).
    /// The batch it came in isn't stored.
    ConflictingEvent {
        /// The id both events have.
        id: EventId,
    },
    /// An event from another Machine doesn't follow on from the run of that
    /// Machine's events the log holds, which has no gaps (ADR 0011, 0073).
    /// The batch it came in isn't stored.
    EventOutOfSequence {
        /// The event that doesn't fit.
        id: EventId,
        /// The sequence number it had to have: one past the highest held,
        /// counting the events before it in the batch.
        expected: u64,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BeforeMigration(_) => f.write_str("couldn't proceed with the database upgrade"),
            Self::Database(_) => f.write_str("the history database failed"),
            Self::Corrupt { reason } => write!(f, "the history database is damaged: {reason}"),
            Self::NewerSchema { found, supported } => write!(
                f,
                "the history database is from a newer Concierge (schema {found}, this build \
                 knows up to {supported})"
            ),
            Self::Unwritable { reason } => write!(f, "the event can't be stored: {reason}"),
            Self::SequenceExhausted => f.write_str("this Machine has run out of event numbers"),
            Self::ConflictingEvent { id } => {
                write!(f, "event {id} is already held with different content")
            }
            Self::EventOutOfSequence { id, expected } => {
                write!(
                    f,
                    "event {id} doesn't follow the events held: expected #{expected}"
                )
            }
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::BeforeMigration(error) => Some(error.as_ref()),
            Self::Database(error) => Some(error),
            _ => None,
        }
    }
}

/// The SQLite error behind [`StoreError::Database`]. Its message is for
/// logs; nothing outside the store should depend on what it says.
#[derive(Debug)]
pub struct DatabaseError(rusqlite::Error);

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl Error for DatabaseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

#[doc(hidden)]
impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(DatabaseError(error))
    }
}

/// The log's failures are the store's own, with the store's messages.
impl From<LogError> for StoreError {
    fn from(error: LogError) -> Self {
        match error {
            LogError::BeforeMigration(error) => Self::BeforeMigration(error),
            LogError::Database(error) => Self::Database(DatabaseError(error)),
            LogError::Corrupt { reason } => Self::Corrupt { reason },
            LogError::NewerSchema { found, supported } => Self::NewerSchema { found, supported },
            LogError::Unwritable { reason } => Self::Unwritable { reason },
            LogError::SequenceExhausted => Self::SequenceExhausted,
            LogError::ConflictingEvent { id } => Self::ConflictingEvent { id },
            LogError::EventOutOfSequence { id, expected } => {
                Self::EventOutOfSequence { id, expected }
            }
            other => Self::Corrupt {
                reason: other.to_string(),
            },
        }
    }
}

impl From<Corrupt> for StoreError {
    fn from(error: Corrupt) -> Self {
        Self::Corrupt { reason: error.0 }
    }
}
