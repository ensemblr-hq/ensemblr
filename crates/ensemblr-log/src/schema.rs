//! The database, its migrations and its Machine id.

use std::time::Duration;

use ensemblr_base::MachineId;
use rusqlite::{Connection, OptionalExtension as _, params};
use uuid::Uuid;

use crate::error::{LogError, corrupt};

/// The log's own tables, for an app whose database starts on this crate:
/// put it first in the app's list of migrations. The events table keeps each
/// event's subject in `subject_kind` and `subject`, as
/// [`Subjects::Tagged`](crate::Subjects::Tagged) reads them.
///
/// `position` is the order events arrived on this Machine and never leaves
/// it; the order every Machine agrees on is `(hlc, machine, sequence)`.
/// Events are never updated or deleted. A later change to these tables
/// ships as another constant each app appends to its own list.
pub const LOG_V1: &str = r"
CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE events (
    position INTEGER PRIMARY KEY,
    machine BLOB NOT NULL,
    sequence INTEGER NOT NULL,
    hlc INTEGER NOT NULL,
    subject_kind TEXT,
    subject BLOB,
    payload TEXT NOT NULL,
    seal TEXT,
    UNIQUE (machine, sequence),
    CHECK ((subject_kind IS NULL) = (subject IS NULL))
) STRICT;
CREATE INDEX events_in_order ON events (hlc, machine, sequence);
CREATE INDEX events_of_subject ON events (subject_kind, subject, hlc, machine, sequence);

CREATE TRIGGER events_are_never_updated BEFORE UPDATE ON events
BEGIN
    SELECT RAISE(ABORT, 'events are append-only');
END;
CREATE TRIGGER events_are_never_deleted BEFORE DELETE ON events
BEGIN
    SELECT RAISE(ABORT, 'events are append-only');
END;

-- Each scope's events in log order, as the app's projection files them
-- (crate::scopes).
CREATE TABLE event_scopes (
    kind INTEGER NOT NULL,
    scope BLOB NOT NULL,
    hlc INTEGER NOT NULL,
    machine BLOB NOT NULL,
    sequence INTEGER NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (kind, scope, hlc, machine, sequence)
) STRICT, WITHOUT ROWID;
";

/// Sets `connection` up for the log and brings its schema up to date: the
/// first `PRAGMA user_version` entries of `migrations` are applied already,
/// and the rest are applied in one transaction, after which `user_version`
/// is their number. A released migration never changes; a change appends
/// one.
///
/// Readers carry on while the one writer commits (WAL), and every commit
/// reaches the disk before it returns (`synchronous = FULL`), so a power cut
/// can't lose an event whose sequence number the next one would reuse
/// (ADR 0011).
///
/// # Errors
///
/// [`LogError::NewerSchema`] for a database with more migrations applied
/// than `migrations` has, [`LogError::Corrupt`] for a negative
/// `user_version`, and [`LogError::Database`] when SQLite fails, a
/// migration included. Nothing changes then.
pub fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<(), LogError> {
    migrate_before_writing(connection, migrations, || Ok(()))
}

/// Updates the schema on `connection` to match `migrations`, calling
/// `before_migration` only when there are migrations to apply and before
/// writing them. A candidate that confirms here cannot roll itself back
/// if its migration then fails.
///
/// # Errors
///
/// As [`migrate`], or [`LogError::BeforeMigration`] if the callback fails.
pub fn migrate_before_writing(
    connection: &mut Connection,
    migrations: &[&str],
    before_migration: impl FnOnce() -> Result<(), Box<dyn std::error::Error + Send + Sync>>,
) -> Result<(), LogError> {
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    let transaction = connection.transaction()?;
    let found: i64 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let supported = i64::try_from(migrations.len()).unwrap_or(i64::MAX);
    if found > supported {
        return Err(LogError::NewerSchema { found, supported });
    }
    let applied =
        usize::try_from(found).map_err(|_| corrupt(format!("negative schema version {found}")))?;
    if applied == migrations.len() {
        return Ok(());
    }
    before_migration().map_err(LogError::BeforeMigration)?;
    for migration in migrations.iter().skip(applied) {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, "user_version", supported)?;
    transaction.commit()?;
    Ok(())
}

/// This database's Machine id: the one in `meta`, made up and kept there
/// the first time (ADR 0011).
///
/// # Errors
///
/// [`LogError::Corrupt`] when the one kept isn't an id, and
/// [`LogError::Database`] when SQLite fails.
pub fn machine_id(connection: &Connection) -> Result<MachineId, LogError> {
    let saved: Option<String> = connection
        .query_row("SELECT value FROM meta WHERE key = 'machine'", [], |row| {
            row.get(0)
        })
        .optional()?;
    if let Some(saved) = saved {
        return saved
            .parse()
            .map_err(|error: ensemblr_base::ParseIdError| corrupt(error.to_string()));
    }
    let machine = MachineId::from_uuid(Uuid::new_v4());
    connection.execute(
        "INSERT INTO meta (key, value) VALUES ('machine', ?1)",
        params![machine.to_string()],
    )?;
    Ok(machine)
}
