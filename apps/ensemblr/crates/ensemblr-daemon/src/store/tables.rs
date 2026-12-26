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
    CREATE TABLE IF NOT EXISTS fleet_automations (
        key TEXT PRIMARY KEY,
        duty TEXT NOT NULL
    ) STRICT;
    CREATE TABLE IF NOT EXISTS automation_groups (
        grp INTEGER NOT NULL,
        started TEXT NOT NULL,
        run TEXT NOT NULL,
        PRIMARY KEY (grp, started)
    ) STRICT;";

/// Makes the tables that are missing.
///
/// # Errors
///
/// SQLite's error when one can't be made.
pub(super) fn add(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(TABLES)
}
