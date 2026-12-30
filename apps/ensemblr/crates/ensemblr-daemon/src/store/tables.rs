//! The tables added without a new schema version, so the release before can
//! still open the store and the release keeps its rollback (ADR 0271).

use rusqlite::Connection;

/// Each is made when the store opens, and a release that doesn't know it
/// leaves it alone.
const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS automation_pickup_runs (
        run TEXT PRIMARY KEY,
        project TEXT NOT NULL,
        report TEXT NOT NULL
    ) STRICT;
    CREATE TABLE IF NOT EXISTS automation_interrupted (
        workspace TEXT PRIMARY KEY
    ) STRICT;
    CREATE TABLE IF NOT EXISTS automation_approved_links (
        project TEXT NOT NULL,
        automation TEXT NOT NULL,
        fingerprint BLOB NOT NULL,
        PRIMARY KEY (project, automation)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS automation_approved_repository (
        project TEXT NOT NULL,
        automation TEXT NOT NULL,
        repository TEXT,
        moved INTEGER NOT NULL DEFAULT 0,
        found TEXT,
        PRIMARY KEY (project, automation)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS fleet_repositories (
        repository TEXT NOT NULL,
        key TEXT NOT NULL,
        duty TEXT NOT NULL,
        PRIMARY KEY (repository, key)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS automation_charges (
        project TEXT NOT NULL,
        repository TEXT NOT NULL,
        PRIMARY KEY (project, repository)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS fleet_automations (
        key TEXT PRIMARY KEY,
        duty TEXT NOT NULL
    ) STRICT;
    CREATE TABLE IF NOT EXISTS automation_groups (
        grp INTEGER NOT NULL,
        started TEXT NOT NULL,
        run TEXT NOT NULL,
        PRIMARY KEY (grp, started)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS memories (
        id TEXT PRIMARY KEY,
        scope TEXT,
        scope_id TEXT,
        name TEXT,
        kind TEXT,
        description TEXT,
        body TEXT,
        saved_by TEXT,
        saved_at INTEGER
    ) STRICT;
    CREATE INDEX IF NOT EXISTS memories_by_place ON memories (scope, scope_id, name);
    CREATE TABLE IF NOT EXISTS memory_seen (
        source TEXT NOT NULL,
        hash TEXT NOT NULL,
        PRIMARY KEY (source, hash)
    ) STRICT;
    CREATE TABLE IF NOT EXISTS memory_switch (
        one INTEGER PRIMARY KEY CHECK (one = 1),
        revision INTEGER NOT NULL,
        shared INTEGER NOT NULL
    ) STRICT;";

/// Makes the tables that are missing, and marks the process groups the last
/// daemon left that may be an automation's ([`crate::leftovers::link_unknown`]).
///
/// # Errors
///
/// SQLite's error when either can't be done.
pub(super) fn add(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(TABLES)?;
    crate::leftovers::link_unknown(connection)
}
