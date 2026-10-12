//! The database schema and its migrations, tracked in `user_version`.

use rusqlite::Connection;

use crate::error::StoreError;

/// Each migration takes the schema from its index to the next version. A
/// released migration never changes; a schema change adds one at the end.
const MIGRATIONS: &[&str] = &[
    // 1: the log, the projections rebuilt from it and the search index.
    r"
    CREATE TABLE meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    ) STRICT;

    -- The log (ADR 0011). `position` is the order events arrived on this
    -- Machine; it never leaves it. The order every Machine agrees on is
    -- (hlc, machine, sequence).
    CREATE TABLE events (
        position INTEGER PRIMARY KEY,
        machine BLOB NOT NULL,
        sequence INTEGER NOT NULL,
        hlc INTEGER NOT NULL,
        task BLOB,
        payload TEXT NOT NULL,
        UNIQUE (machine, sequence)
    ) STRICT;
    CREATE INDEX events_in_order ON events (hlc, machine, sequence);
    CREATE INDEX events_of_task ON events (task, hlc, machine, sequence);

    CREATE TRIGGER events_are_never_updated BEFORE UPDATE ON events
    BEGIN
        SELECT RAISE(ABORT, 'events are append-only');
    END;
    CREATE TRIGGER events_are_never_deleted BEFORE DELETE ON events
    BEGIN
        SELECT RAISE(ABORT, 'events are append-only');
    END;

    -- Projections. Each row keeps the record the domain type reads back
    -- from, plus the columns queries sort and filter on.
    CREATE TABLE projects (
        id BLOB PRIMARY KEY,
        name TEXT NOT NULL,
        record TEXT NOT NULL
    ) STRICT;

    CREATE TABLE tasks (
        id BLOB PRIMARY KEY,
        title TEXT,
        archived INTEGER NOT NULL,
        created INTEGER NOT NULL,
        last_activity INTEGER NOT NULL,
        record TEXT NOT NULL
    ) STRICT;
    CREATE INDEX tasks_by_activity ON tasks (last_activity DESC, id);

    CREATE TABLE automations (
        id BLOB PRIMARY KEY,
        name TEXT NOT NULL,
        record TEXT NOT NULL
    ) STRICT;

    CREATE TABLE runs (
        id BLOB PRIMARY KEY,
        automation BLOB NOT NULL,
        started INTEGER NOT NULL,
        record TEXT NOT NULL
    ) STRICT;
    CREATE INDEX runs_of_automation ON runs (automation, started DESC, id);

    CREATE TABLE outputs (
        task BLOB NOT NULL,
        path TEXT NOT NULL,
        change TEXT NOT NULL,
        PRIMARY KEY (task, path)
    ) STRICT;

    -- Full-text search over message text and tool output. The rowid is the
    -- event's position. The last word of a query matches as a prefix, and
    -- the prefix indexes keep a short one from scanning every term.
    CREATE VIRTUAL TABLE search USING fts5(
        text,
        tokenize = 'unicode61 remove_diacritics 2',
        prefix = '1 2 3'
    );
    ",
    // 2: how a Run ended. NULL until a `RunEnded` event says so.
    "ALTER TABLE runs ADD COLUMN outcome TEXT;",
    // 3: the Machine that recorded the Run's start, so a daemon closes only
    // the Runs it started itself. Filled in when the projections rebuild.
    "ALTER TABLE runs ADD COLUMN machine BLOB;",
    // 4: where a pinned Task sits among the pinned ones, NULL for a Task
    // that isn't pinned.
    "ALTER TABLE tasks ADD COLUMN pinned INTEGER;",
    // 5: where an unpinned Task sits in its list, the highest first; where
    // the user placed a Project, NULL for one never placed; and whether the
    // Project was deleted, which keeps it known for the transcripts its
    // Tasks left in its directory's entry. Filled in when the projections
    // rebuild.
    r"
    ALTER TABLE tasks ADD COLUMN place INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE projects ADD COLUMN rank INTEGER;
    ALTER TABLE projects ADD COLUMN deleted INTEGER NOT NULL DEFAULT 0;
    ",
    // 6: where the user placed an Automation, NULL for one never placed.
    // Filled in when the projections rebuild.
    "ALTER TABLE automations ADD COLUMN rank INTEGER;",
    // 7: the Task a Run is, so a Task's `claude` can be told it is one.
    // Filled in when the projections rebuild.
    r"
    ALTER TABLE runs ADD COLUMN task BLOB;
    CREATE INDEX runs_of_task ON runs (task);
    ",
    // 8: the Tasks the user deleted, kept for Storage with the record they
    // had, so their files on disk stay known (ADR 0051). Their Outputs stay
    // in `outputs`. Filled in when the projections rebuild.
    r"
    CREATE TABLE deleted_tasks (
        id BLOB PRIMARY KEY,
        title TEXT,
        created INTEGER NOT NULL,
        last_activity INTEGER NOT NULL,
        deleted INTEGER NOT NULL,
        record TEXT NOT NULL
    ) STRICT;
    ",
    // 9: Connectors (ADR 0056). What a Project, a Task or an Automation
    // says about them, NULL for nothing, filled in when the projections
    // rebuild; and the catalog of every Connector a `claude` on this Machine
    // reported, which is local and never rebuilt from the log. A server
    // from one directory's configuration is that directory's, so an entry
    // is a name and a directory, '' for a server every `claude` loads.
    r"
    ALTER TABLE projects ADD COLUMN connectors TEXT;
    ALTER TABLE tasks ADD COLUMN connectors TEXT;
    ALTER TABLE automations ADD COLUMN connectors TEXT;
    CREATE TABLE connectors (
        name TEXT NOT NULL,
        directory TEXT NOT NULL,
        seen INTEGER NOT NULL,
        record TEXT NOT NULL,
        PRIMARY KEY (name, directory)
    ) STRICT;
    ",
];

/// The schema version this build writes.
pub(crate) fn latest_version() -> i64 {
    i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX)
}

/// Sets the connection up and brings the schema to the latest version.
pub(crate) fn prepare(connection: &mut Connection) -> Result<(), StoreError> {
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    // WAL lets readers carry on while the one writer commits.
    connection.pragma_update(None, "journal_mode", "WAL")?;
    // FULL syncs every commit. NORMAL could lose a committed event in a power
    // cut, and the next one would reuse its sequence number (ADR 0011).
    connection.pragma_update(None, "synchronous", "FULL")?;
    migrate(connection)
}

fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    let transaction = connection.transaction()?;
    let found: i64 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let supported = latest_version();
    if found > supported {
        return Err(StoreError::NewerSchema { found, supported });
    }
    let applied = usize::try_from(found).map_err(|_| StoreError::Corrupt {
        reason: format!("negative schema version {found}"),
    })?;
    for migration in MIGRATIONS.iter().skip(applied) {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, "user_version", supported)?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{latest_version, prepare};
    use crate::error::StoreError;

    #[test]
    fn a_new_database_gets_the_latest_schema() {
        let mut connection = Connection::open_in_memory().unwrap();

        prepare(&mut connection).unwrap();

        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, latest_version());
    }

    #[test]
    fn preparing_twice_changes_nothing() {
        let mut connection = Connection::open_in_memory().unwrap();

        prepare(&mut connection).unwrap();
        prepare(&mut connection).unwrap();
    }

    #[test]
    fn a_database_from_a_newer_concierge_is_refused() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();

        let error = prepare(&mut connection).unwrap_err();

        assert!(matches!(error, StoreError::NewerSchema { .. }));
    }
}
