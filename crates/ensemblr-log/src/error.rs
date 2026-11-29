//! What can go wrong in the log.

use ensemblr_event::EventId;

/// A log operation that failed. Nothing it would have written is kept.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LogError {
    /// The caller refused to allow a pending schema migration.
    #[error("couldn't proceed with the database migration")]
    BeforeMigration(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// SQLite failed: the file can't be opened, the disk is full, another
    /// process holds the write lock, and so on.
    #[error("the log's database failed")]
    Database(#[from] rusqlite::Error),
    /// The database holds something that doesn't read back: data written by
    /// hand, or damaged on disk.
    #[error("the log is damaged: {reason}")]
    Corrupt {
        /// What didn't read back.
        reason: String,
    },
    /// A newer version wrote the database, with migrations this one
    /// doesn't have.
    #[error("the log is from a newer version (schema {found}, this build knows up to {supported})")]
    NewerSchema {
        /// The schema version in the file.
        found: i64,
        /// The newest schema version this build knows.
        supported: i64,
    },
    /// An event this log can't hold, such as one about a kind of subject its
    /// table has no place for.
    #[error("the event can't be stored: {reason}")]
    Unwritable {
        /// Why it can't be stored.
        reason: String,
    },
    /// This Machine has written so many events that the next sequence number
    /// doesn't fit in the database.
    #[error("this Machine has run out of event numbers")]
    SequenceExhausted,
    /// Another Machine's event has an id the log already holds, with other
    /// content. Ids are never reused, so that Machine was restored from an
    /// old backup, or two Machines share an id (ADR 0011, 0073).
    #[error("event {id} is already held with different content")]
    ConflictingEvent {
        /// The id both events have.
        id: EventId,
    },
    /// Another Machine's event doesn't follow on from the run of that
    /// Machine's events the log holds, which has no gaps (ADR 0011, 0073).
    #[error("event {id} doesn't follow the events held: expected #{expected}")]
    EventOutOfSequence {
        /// The event that doesn't fit.
        id: EventId,
        /// The sequence number it had to have: one past the highest held.
        expected: u64,
    },
}

pub(crate) fn corrupt(reason: impl Into<String>) -> LogError {
    LogError::Corrupt {
        reason: reason.into(),
    }
}
