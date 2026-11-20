//! The database schema and its migrations, tracked in `user_version`.

use rusqlite::Connection;

use super::StoreError;

/// Each migration, in order. Migration `n` brings `user_version` from `n`
/// to `n + 1`. Never change one that has shipped; add another.
///
/// Times are milliseconds since the Unix epoch. Ids are hyphenated UUIDs.
/// Codes and tokens are kept only as their SHA-256.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE accounts (
        id TEXT PRIMARY KEY,
        email TEXT NOT NULL UNIQUE,
        created INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE machines (
        id TEXT PRIMARY KEY,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        token_hash BLOB NOT NULL UNIQUE,
        signed_in INTEGER NOT NULL,
        last_seen INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX machines_by_account ON machines (account);

    CREATE TABLE codes (
        email TEXT PRIMARY KEY,
        code_hash BLOB NOT NULL,
        expires INTEGER NOT NULL,
        attempts INTEGER NOT NULL
    ) STRICT;

    -- Nothing writes Published copies before phase 20; the CLI already
    -- removes them.
    CREATE TABLE published_copies (
        id TEXT PRIMARY KEY,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        task TEXT NOT NULL,
        published INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX published_copies_by_account ON published_copies (account);
",
    // Phase 19: the replicated log, blobs, turn leases and run requests
    // (ADR 0073, 0074, 0077, 0078).
    "
    -- A Machine's events outlive the Machine's sign-in, so `machine` is
    -- no foreign key. `position` is the order the server took them in,
    -- which is the order a pull answers in.
    CREATE TABLE events (
        position INTEGER PRIMARY KEY,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        machine TEXT NOT NULL,
        sequence INTEGER NOT NULL,
        hlc INTEGER NOT NULL,
        task TEXT,
        payload TEXT NOT NULL,
        received INTEGER NOT NULL,
        UNIQUE (account, machine, sequence)
    ) STRICT;
    CREATE INDEX events_by_task ON events (account, task) WHERE task IS NOT NULL;

    -- The highest sequence the server holds of each Machine's events, kept
    -- in step with `events` by the transaction that stores them, so neither
    -- a push nor a pull has to scan the log to find it.
    CREATE TABLE event_heads (
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        machine TEXT NOT NULL,
        sequence INTEGER NOT NULL,
        PRIMARY KEY (account, machine)
    ) STRICT;

    -- The bytes are files on disk; this is what the Account holds of them.
    CREATE TABLE blobs (
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        hash TEXT NOT NULL,
        size INTEGER NOT NULL,
        created INTEGER NOT NULL,
        PRIMARY KEY (account, hash)
    ) STRICT;

    -- `machine` is no foreign key either: a lease whose Machine was signed
    -- out is ended by the sweep, which tells the others. A lease that ended
    -- without its Machine releasing it stays, `ended`, until the next claim
    -- or the Machine's release replaces it, or a day passes: that is how the next Machine to
    -- claim the turn learns whom it cut off. `lease` numbers each grant.
    CREATE TABLE turns (
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        task TEXT NOT NULL,
        machine TEXT NOT NULL,
        machine_name TEXT NOT NULL,
        lease INTEGER NOT NULL,
        since INTEGER NOT NULL,
        expires INTEGER NOT NULL,
        ended INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (account, task)
    ) STRICT;

    -- The last lease number granted. A row of `turns` goes away, so the
    -- number can't be read from them without reusing one.
    CREATE TABLE lease_counter (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        value INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE run_requests (
        id TEXT PRIMARY KEY,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        automation TEXT NOT NULL,
        home TEXT NOT NULL REFERENCES machines (id) ON DELETE CASCADE,
        requested_by TEXT NOT NULL,
        requested_by_name TEXT NOT NULL,
        requested_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX run_requests_by_home ON run_requests (home, requested_at);
",
    // Phase 21: shared Tasks and per-receiving-Machine acknowledgements.
    "
    CREATE TABLE shared_tasks (
        task TEXT PRIMARY KEY,
        owner TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        since INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE collaborators (
        task TEXT NOT NULL REFERENCES shared_tasks(task) ON DELETE CASCADE,
        account TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        invited INTEGER NOT NULL,
        removed INTEGER,
        PRIMARY KEY (task, account)
    ) STRICT;
    CREATE INDEX collaborators_by_account ON collaborators(account, task);
    CREATE INDEX events_shared_by_task ON events(task, position) WHERE task IS NOT NULL;
    CREATE TABLE share_cursors (
        machine TEXT NOT NULL,
        task TEXT NOT NULL,
        position INTEGER NOT NULL,
        PRIMARY KEY (machine, task)
    ) STRICT;
    ALTER TABLE turns ADD COLUMN holder_account TEXT;
    -- The last event position given out. `events.position` alone would
    -- reuse the newest positions once an Account's events are deleted,
    -- behind cursors that have passed them.
    CREATE TABLE event_counter (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        value INTEGER NOT NULL
    ) STRICT;
    INSERT INTO event_counter (id, value) SELECT 1, coalesce(max(position), 0) FROM events;
    ",
    // Phase 20: Published copies and removing a Task from the server for
    // good (ADR 0095).
    "
    -- The copy's JSON document, which the page is rendered from each time
    -- it is opened.
    ALTER TABLE published_copies ADD COLUMN document TEXT NOT NULL DEFAULT '';
    ALTER TABLE published_copies ADD COLUMN title TEXT;
    CREATE INDEX published_copies_by_task ON published_copies (account, task);

    -- The blobs a copy names, by the place of each in its list of files.
    CREATE TABLE published_files (
        copy TEXT NOT NULL REFERENCES published_copies (id) ON DELETE CASCADE,
        number INTEGER NOT NULL,
        hash TEXT NOT NULL,
        PRIMARY KEY (copy, number)
    ) STRICT;
    CREATE INDEX published_files_by_hash ON published_files (hash);

    -- Tasks removed for good. Their later events are stored as tombstones.
    CREATE TABLE removed_tasks (
        task TEXT PRIMARY KEY,
        account TEXT NOT NULL,
        removed INTEGER NOT NULL
    ) STRICT;

    -- A removal as each Account concerned numbers it: `id` is what a pull
    -- answers as `removed_through`.
    CREATE TABLE task_removals (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        task TEXT NOT NULL
    ) STRICT;
    CREATE INDEX task_removals_by_account ON task_removals (account, id);

    -- A visitor signed in to read Published copies. Only the token's hash.
    CREATE TABLE web_sessions (
        token_hash BLOB PRIMARY KEY,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        created INTEGER NOT NULL,
        expires INTEGER NOT NULL
    ) STRICT;
    ",
    // ADR 0098: the server reads an envelope and never a payload. Nothing
    // has shipped, so a server holds no log to carry over: the log, its
    // sharing and its removals start empty, and each Machine pushes its
    // events again.
    "
    DROP TABLE events;
    DROP TABLE task_removals;
    DELETE FROM event_heads;
    DELETE FROM collaborators;
    DELETE FROM shared_tasks;
    DELETE FROM share_cursors;
    DELETE FROM removed_tasks;

    -- `payload` is the base64 the Machine sent, empty for a tombstone.
    -- Everything else but the position is the envelope. `invites` and
    -- `removes` are Account ids, `sealed` is a JSON list the server keeps
    -- and passes on untouched.
    CREATE TABLE events (
        position INTEGER PRIMARY KEY,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        machine TEXT NOT NULL,
        sequence INTEGER NOT NULL,
        hlc INTEGER NOT NULL,
        task TEXT,
        scope TEXT,
        key TEXT NOT NULL,
        starts_task INTEGER NOT NULL DEFAULT 0,
        invites TEXT,
        removes TEXT,
        sealed TEXT,
        tombstoned INTEGER NOT NULL DEFAULT 0,
        payload TEXT NOT NULL,
        received INTEGER NOT NULL,
        UNIQUE (account, machine, sequence)
    ) STRICT;
    CREATE INDEX events_by_task ON events (account, task) WHERE task IS NOT NULL;
    CREATE INDEX events_by_scope ON events (account, scope) WHERE scope IS NOT NULL;
    CREATE INDEX events_shared_by_task ON events (task, position) WHERE task IS NOT NULL;

    -- The blobs each event names, by the event's position.
    CREATE TABLE event_blobs (
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        hash TEXT NOT NULL,
        PRIMARY KEY (position, hash)
    ) STRICT;
    CREATE INDEX event_blobs_by_hash ON event_blobs (account, hash);

    -- Things other than Tasks removed from an Account for good, by scope
    -- (ADR 0097). Their later events are stored as tombstones.
    CREATE TABLE removed_scopes (
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        scope TEXT NOT NULL,
        removed INTEGER NOT NULL,
        PRIMARY KEY (account, scope)
    ) STRICT;

    -- A removal, of a Task or any other scope, as each Account concerned
    -- numbers it: `id` is what a pull answers as `removed_through`.
    CREATE TABLE removals (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        account TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        scope TEXT NOT NULL
    ) STRICT;
    CREATE INDEX removals_by_account ON removals (account, id);

    -- The Account key wrapped with the Recovery key, and the Account's
    -- public key for Collaborators. The server can read neither.
    ALTER TABLE accounts ADD COLUMN wrapped_key TEXT;
    ALTER TABLE accounts ADD COLUMN public_key TEXT;
    ",
    // ADR 0098: a Published copy is rendered and encrypted on the Machine.
    // The server keeps the ciphertext and never a title. The copies a
    // server holds are plaintext from before, so they go. Nothing has
    // shipped, so their blobs are left as they are.
    "
    DELETE FROM published_copies;
    ALTER TABLE published_copies DROP COLUMN title;
    ALTER TABLE published_copies DROP COLUMN document;
    ALTER TABLE published_copies ADD COLUMN document BLOB NOT NULL DEFAULT x'';
    ",
    // A removal binds the Accounts it concerns and no others: a row for each,
    // so an Account that never shared a Task can't close its id to the
    // Accounts that did, or tombstone their events by claiming to have
    // started it.
    "
    -- `remover` is 1 on the row of the Account that removed the Task, 0 on
    -- those of the Accounts it concerned.
    CREATE TABLE removed_task_accounts (
        task TEXT NOT NULL,
        account TEXT NOT NULL,
        removed INTEGER NOT NULL,
        remover INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (task, account)
    ) STRICT;
    INSERT INTO removed_task_accounts (task, account, removed, remover)
        SELECT task, account, removed, 1 FROM removed_tasks;
    DROP TABLE removed_tasks;
    ALTER TABLE removed_task_accounts RENAME TO removed_tasks;
    ",
    // Phase 16: the app each Machine runs. A Machine gets only its own
    // app's events, turns and shared Tasks, so each table that answers a
    // pull or a list of turns says whose it is: a stream outlives its
    // Machine's row. Everything from before is Concierge's.
    "
    ALTER TABLE machines ADD COLUMN app TEXT NOT NULL DEFAULT 'concierge';
    ALTER TABLE event_heads ADD COLUMN app TEXT NOT NULL DEFAULT 'concierge';
    ALTER TABLE turns ADD COLUMN app TEXT NOT NULL DEFAULT 'concierge';
    ALTER TABLE shared_tasks ADD COLUMN app TEXT NOT NULL DEFAULT 'concierge';
    ",
    // ADR 0133: a thing comes back into an Account that removed it when a
    // move brings it. `through` is NULL while the removal takes every event
    // of its scope, now and later; once the thing came back, it is how far
    // the removal reached then, one number per Machine, as JSON.
    "
    ALTER TABLE removals ADD COLUMN through TEXT;
    ",
    // ADR 0172: events count against the Account's limit, as the bytes
    // their payloads take as stored. Each stream keeps its own total, so a
    // batch needn't add up the whole log.
    "
    ALTER TABLE event_heads ADD COLUMN bytes INTEGER NOT NULL DEFAULT 0;
    UPDATE event_heads SET bytes = (
        SELECT COALESCE(SUM(length(payload)), 0) FROM events
        WHERE events.account = event_heads.account AND events.machine = event_heads.machine
    );
    ",
    // ADR 0202: an event is charged for its row, key, sealed keys and
    // blobs too. 512 and 128 are `EVENT_ROW_BYTES` and `EVENT_BLOB_BYTES`
    // as this migration shipped.
    "
    UPDATE event_heads SET bytes = (
        SELECT COALESCE(SUM(512 + length(CAST(key AS BLOB)) + length(CAST(payload AS BLOB))
                            + coalesce(length(CAST(sealed AS BLOB)), 0)
                            + 128 * (SELECT count(*) FROM event_blobs b
                                     WHERE b.position = events.position)), 0)
        FROM events
        WHERE events.account = event_heads.account AND events.machine = event_heads.machine
    );
    ",
    // The turn sweep looks only for leases not yet ended, every few seconds.
    "
    CREATE INDEX turns_by_expiry ON turns (ended, expires);
    ",
    // Recording a removal looks for the Account's open one of that scope.
    "
    CREATE INDEX removals_open_by_scope ON removals (account, scope) WHERE through IS NULL;
    ",
    // Deleting an Account drops its own Task removal guards now; these are
    // the ones Accounts deleted before left behind.
    "
    DELETE FROM removed_tasks WHERE account NOT IN (SELECT id FROM accounts);
    ",
    // Signing a Machine out drops its shared Task cursors now; these are
    // the ones Machines signed out before left behind. Pulls and Account
    // deletion look up an Account's shared Tasks by their owner.
    "
    DELETE FROM share_cursors WHERE machine NOT IN (SELECT id FROM machines);
    CREATE INDEX shared_tasks_by_owner ON shared_tasks (owner);
    ",
];

/// The schema version this build writes.
fn latest_version() -> i64 {
    i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX)
}

/// Brings the schema to the latest version.
pub(super) fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    let transaction = connection.transaction()?;
    let found: i64 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let supported = latest_version();
    if found > supported {
        return Err(StoreError::NewerSchema { found, supported });
    }
    let applied = usize::try_from(found)
        .map_err(|_| StoreError::Corrupt(format!("the negative schema version {found}")))?;
    for migration in MIGRATIONS.iter().skip(applied) {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, "user_version", supported)?;
    transaction.commit()?;
    Ok(())
}

/// Refuses a schema that isn't the one this build writes, without changing
/// it.
pub(super) fn check_current(connection: &Connection) -> Result<(), StoreError> {
    let found: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let supported = latest_version();
    match found.cmp(&supported) {
        std::cmp::Ordering::Equal => Ok(()),
        std::cmp::Ordering::Greater => Err(StoreError::NewerSchema { found, supported }),
        std::cmp::Ordering::Less => Err(StoreError::OlderSchema { found, supported }),
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{MIGRATIONS, check_current, latest_version, migrate};
    use crate::store::StoreError;
    use crate::store::events::{EVENT_BLOB_BYTES, EVENT_ROW_BYTES};

    #[test]
    fn an_older_database_opens_with_each_streams_events_charged_as_they_are_now() {
        let mut connection = Connection::open_in_memory().unwrap();
        // Just before the migration that charges events again.
        let older = MIGRATIONS
            .iter()
            .position(|migration| migration.contains("SUM(512 + length"))
            .unwrap();
        for migration in &MIGRATIONS[..older] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .pragma_update(None, "user_version", i64::try_from(older).unwrap())
            .unwrap();
        connection
            .execute_batch(
                "INSERT INTO accounts (id, email, created) VALUES ('a', 'ada@example.com', 0);
                 INSERT INTO event_heads (account, machine, sequence, bytes) VALUES ('a', 'm', 2, 4);
                 INSERT INTO events (position, account, machine, sequence, hlc, key, sealed,
                                     tombstoned, payload, received)
                     VALUES (1, 'a', 'm', 1, 0, 'kéy', '[1]', 0, 'AAAA', 0),
                            (2, 'a', 'm', 2, 0, 'k', NULL, 1, '', 0);
                 INSERT INTO event_blobs (account, position, hash) VALUES ('a', 1, 'x'), ('a', 1, 'y');",
            )
            .unwrap();

        migrate(&mut connection).unwrap();

        let bytes: i64 = connection
            .query_row("SELECT bytes FROM event_heads", [], |row| row.get(0))
            .unwrap();
        // The key "kéy" is four bytes; the tombstone keeps its row and key.
        let first = EVENT_ROW_BYTES + 4 + 3 + 4 + 2 * EVENT_BLOB_BYTES;
        let tombstone = EVENT_ROW_BYTES + 1;
        assert_eq!(u64::try_from(bytes).unwrap(), first + tombstone);
    }

    #[test]
    fn an_older_database_loses_the_task_removal_guards_of_deleted_accounts_only() {
        let mut connection = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS
            .iter()
            .position(|migration| {
                migration.contains("DELETE FROM removed_tasks WHERE account NOT IN")
            })
            .unwrap();
        for migration in &MIGRATIONS[..older] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .pragma_update(None, "user_version", i64::try_from(older).unwrap())
            .unwrap();
        connection
            .execute_batch(
                "INSERT INTO accounts (id, email, created) VALUES ('a', 'ada@example.com', 0);
                 INSERT INTO removed_tasks (task, account, removed, remover)
                     VALUES ('t', 'a', 0, 1), ('t', 'gone', 0, 1);",
            )
            .unwrap();

        migrate(&mut connection).unwrap();

        let left: Vec<String> = connection
            .prepare("SELECT account FROM removed_tasks")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(left, ["a"]);
    }

    #[test]
    fn an_older_database_loses_the_shared_task_cursors_of_signed_out_machines_only() {
        let mut connection = Connection::open_in_memory().unwrap();
        let older = MIGRATIONS.len() - 1;
        for migration in &MIGRATIONS[..older] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .pragma_update(None, "user_version", i64::try_from(older).unwrap())
            .unwrap();
        connection
            .execute_batch(
                "INSERT INTO accounts (id, email, created) VALUES ('a', 'ada@example.com', 0);
                 INSERT INTO machines (id, account, name, token_hash, signed_in, last_seen)
                     VALUES ('m', 'a', 'Laptop', x'01', 0, 0);
                 INSERT INTO share_cursors (machine, task, position)
                     VALUES ('m', 't', 3), ('gone', 't', 3);",
            )
            .unwrap();

        migrate(&mut connection).unwrap();

        let left: Vec<String> = connection
            .prepare("SELECT machine FROM share_cursors")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(left, ["m"]);
    }

    #[test]
    fn only_the_current_schema_passes_the_check() {
        let mut connection = Connection::open_in_memory().unwrap();
        let error = check_current(&connection).unwrap_err();
        assert!(matches!(error, StoreError::OlderSchema { found: 0, .. }));
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 0, "the check migrates nothing");
        migrate(&mut connection).unwrap();
        check_current(&connection).unwrap();
        connection
            .pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();
        assert!(matches!(
            check_current(&connection).unwrap_err(),
            StoreError::NewerSchema { .. }
        ));
    }

    #[test]
    fn a_new_database_gets_the_latest_schema_and_every_table_of_it() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        migrate(&mut connection).unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, latest_version());
        for table in [
            "accounts",
            "machines",
            "codes",
            "published_copies",
            "events",
            "event_heads",
            "blobs",
            "turns",
            "lease_counter",
            "run_requests",
            "shared_tasks",
            "collaborators",
            "share_cursors",
            "event_counter",
            "published_files",
            "removed_tasks",
            "removals",
            "event_blobs",
            "removed_scopes",
            "web_sessions",
        ] {
            let found: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(found, 1, "{table}");
        }
        for table in ["machines", "event_heads", "turns", "shared_tasks"] {
            let found: i64 = connection
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name = 'app'"
                    ),
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(found, 1, "{table} says whose app it is");
        }
    }

    #[test]
    fn a_database_from_a_newer_server_is_refused_and_left_as_it_was() {
        let newer = latest_version() + 1;
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .pragma_update(None, "user_version", newer)
            .unwrap();
        let error = migrate(&mut connection).unwrap_err();
        assert!(error.to_string().contains(&newer.to_string()), "{error}");
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, newer);
    }
}
