//! Phase 16's local tables (frozen in step 0): what this Machine keeps
//! about its sync and never syncs. The orchestrator appends [`LOCAL`] to
//! the store's migrations as the wave's next `LOCAL_V*` (after phase 11's
//! `LOCAL_V8`).
//!
//! - `sync_meta`: the engine's cursors and marks by key (A): `shared_applied`,
//!   `removed_after`, `synced_account`.
//! - `inbound_waiting`: other Machines' envelopes this version can't open
//!   yet; every pull tries them again (A).
//! - `event_epochs`: the key epoch each of this Machine's events was sealed
//!   under, so a retry seals the same bytes (A).
//! - `removed_subjects`: Subjects the server removed for good (A); the
//!   events stay in the log.
//! - `workspace_sync`: per Workspace, whether this Machine holds its lease
//!   and under which number (C), and the part it last applied or uploaded
//!   with the digest of what it held then (B).
//! - `context_hashes`: the `.context/` files last uploaded, by size and
//!   modification time, so an unchanged file isn't hashed again (B).
//! - `transcript_held`: how much of each Session's transcript went up (B).
//! - `timeline_sent`: the last timeline entry of each Session that went up
//!   (B).
//! - `parked_messages`: messages sent while another Machine held the
//!   Workspace, waiting for its lease, in order (C).
//! - `pinned_keys`: each Collaborator's public key as first seen, so a
//!   changed one is flagged (C).

/// The tables, in one migration.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the orchestrator registers it as the next LOCAL_V*; delete this then"
    )
)]
pub(crate) const LOCAL: &str = r"
CREATE TABLE sync_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE inbound_waiting (
    machine TEXT NOT NULL,
    sequence INTEGER NOT NULL,
    envelope TEXT NOT NULL,
    PRIMARY KEY (machine, sequence)
) STRICT;

CREATE TABLE event_epochs (
    sequence INTEGER PRIMARY KEY,
    epoch INTEGER NOT NULL
) STRICT;

CREATE TABLE removed_subjects (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    removed_at INTEGER NOT NULL,
    PRIMARY KEY (kind, id)
) STRICT;

CREATE TABLE workspace_sync (
    workspace TEXT PRIMARY KEY,
    lease_held INTEGER NOT NULL DEFAULT 0,
    lease_number INTEGER,
    applied_bundle TEXT,
    uploaded_part INTEGER,
    state_digest BLOB
) STRICT;

CREATE TABLE context_hashes (
    workspace TEXT NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    mtime_ns INTEGER NOT NULL,
    hash TEXT NOT NULL,
    PRIMARY KEY (workspace, path)
) STRICT;

CREATE TABLE transcript_held (
    session TEXT PRIMARY KEY,
    bytes INTEGER NOT NULL,
    hash TEXT NOT NULL,
    parts TEXT NOT NULL
) STRICT;

CREATE TABLE timeline_sent (
    session TEXT PRIMARY KEY,
    through INTEGER NOT NULL
) STRICT;

CREATE TABLE parked_messages (
    workspace TEXT NOT NULL,
    position INTEGER NOT NULL,
    session TEXT NOT NULL,
    message TEXT NOT NULL,
    parked_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, position)
) STRICT;

CREATE TABLE pinned_keys (
    account TEXT PRIMARY KEY,
    public_key TEXT NOT NULL,
    fingerprint TEXT NOT NULL
) STRICT;
";

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    #[test]
    fn the_tables_make_a_schema_sqlite_takes() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(super::LOCAL).unwrap();
        let tables: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 10);
    }
}
