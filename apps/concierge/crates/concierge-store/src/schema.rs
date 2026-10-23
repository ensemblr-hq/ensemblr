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
    // 10: Machines replicate the log (ADR 0073 to 0078). All of it but
    // `file_hashes` is filled in when the projections rebuild.
    //
    // `event_scopes` says which Project, Automation or Run an event is
    // about, in the order the log sorts them in, so a late event rebuilds
    // that one thing and not the whole log. A Task's events are found by
    // `events_of_task`. `kind` is 0 for a Project, 1 for an Automation and
    // 2 for a Run.
    //
    // `folders` and `folder_places` hold the Folders a Project (`owner_kind`
    // 0) or a Task (1) attached, with the Machine each was attached on, and
    // where each Machine has it. `ordinal` keeps the order they were
    // attached in. `scratch_files`, `session_parts` and `project_files` hold
    // what the files events say. `state` is `stored`, `too_large` or
    // `removed`, and `hash` and `size` are NULL where the state has none.
    //
    // `outputs.machine` is the Machine that recorded the file last, so
    // another Machine can tell where an Output is (ADR 0076).
    //
    // `file_hashes` is this Machine's own: what it last read of each file
    // under a Scratch or a Project's directory, so a file whose size and
    // modification time haven't changed isn't read again (ADR 0074). It
    // never replicates and never rebuilds.
    r"
    ALTER TABLE outputs ADD COLUMN machine BLOB;

    CREATE TABLE event_scopes (
        kind INTEGER NOT NULL,
        scope BLOB NOT NULL,
        hlc INTEGER NOT NULL,
        machine BLOB NOT NULL,
        sequence INTEGER NOT NULL,
        position INTEGER NOT NULL,
        PRIMARY KEY (kind, scope, hlc, machine, sequence)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE folders (
        owner_kind INTEGER NOT NULL,
        owner BLOB NOT NULL,
        folder TEXT NOT NULL,
        attached_on BLOB NOT NULL,
        ordinal INTEGER NOT NULL,
        PRIMARY KEY (owner_kind, owner, folder)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE folder_places (
        owner_kind INTEGER NOT NULL,
        owner BLOB NOT NULL,
        folder TEXT NOT NULL,
        machine BLOB NOT NULL,
        path TEXT NOT NULL,
        PRIMARY KEY (owner_kind, owner, folder, machine)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE scratch_files (
        task BLOB NOT NULL,
        path TEXT NOT NULL,
        state TEXT NOT NULL,
        hash BLOB,
        size INTEGER,
        machine BLOB NOT NULL,
        hlc INTEGER NOT NULL,
        PRIMARY KEY (task, path)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE session_parts (
        task BLOB NOT NULL,
        part INTEGER NOT NULL,
        session BLOB NOT NULL,
        hash BLOB NOT NULL,
        size INTEGER NOT NULL,
        PRIMARY KEY (task, part)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE project_files (
        project BLOB NOT NULL,
        root TEXT NOT NULL,
        path TEXT NOT NULL,
        state TEXT NOT NULL,
        hash BLOB,
        size INTEGER,
        base BLOB,
        machine BLOB NOT NULL,
        hlc INTEGER NOT NULL,
        PRIMARY KEY (project, root, path)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE file_hashes (
        path TEXT PRIMARY KEY,
        size INTEGER NOT NULL,
        mtime_nanos INTEGER NOT NULL,
        hash BLOB NOT NULL
    ) STRICT, WITHOUT ROWID;
    ",
    // 11: Tasks shared between Accounts (ADR 0066, 0086).
    //
    // `machine_accounts` is the Account of each of another Account's
    // Machines whose events arrived because a Task is shared. This
    // Account's own Machines are never in it. It fills as those events
    // arrive and never rebuilds: the fold reads it to tell another
    // Account's events from this one's.
    //
    // `collaborators` is who the Account that started a Task invited, in
    // the order of `ordinal`, with `removed` 1 once it removed them.
    // `tasks.owner` and `tasks.owner_email` are the Account that started a
    // Task another Account shared with this one, NULL for this Account's
    // own. Both are filled in when the projections rebuild.
    r"
    CREATE TABLE machine_accounts (
        machine BLOB PRIMARY KEY,
        account BLOB NOT NULL,
        email TEXT NOT NULL
    ) STRICT;

    CREATE TABLE collaborators (
        task BLOB NOT NULL,
        account BLOB NOT NULL,
        email TEXT NOT NULL,
        removed INTEGER NOT NULL,
        ordinal INTEGER NOT NULL,
        PRIMARY KEY (task, account)
    ) STRICT, WITHOUT ROWID;

    ALTER TABLE tasks ADD COLUMN owner BLOB;
    ALTER TABLE tasks ADD COLUMN owner_email TEXT;
    ",
    // 12: `tasks.conversation_started` is 1 once the Task had a message
    // from the user or its Harness started a session, which fixes its
    // Harness (ADR 0088). Filled in when the projections rebuild.
    r"
    ALTER TABLE tasks ADD COLUMN conversation_started INTEGER NOT NULL DEFAULT 0;
    ",
    // 13: Concierge Skills (ADR 0090). `id` is `scope::skill_id` of the name,
    // which keeps the event scopes and the rows apart by one key; `kind` 4 of
    // `event_scopes` is a Skill. Filled in when the projections rebuild.
    r"
    CREATE TABLE skills (
        id BLOB PRIMARY KEY,
        name TEXT NOT NULL UNIQUE,
        text TEXT NOT NULL,
        enabled INTEGER NOT NULL
    ) STRICT;
    ",
    // 14: removing a Task for good (ADR 0079, 0095). The one update an event
    // may have is the rewrite of the payload of a Task's event to that Task's
    // tombstone, `{"group":"tombstone","task":"<id>"}`, which
    // `concierge_event::tombstone` writes. Any other update, and every
    // delete, still aborts.
    r#"
    DROP TRIGGER events_are_never_updated;
    CREATE TRIGGER events_are_never_updated BEFORE UPDATE ON events
    WHEN NOT (
        OLD.task IS NOT NULL
        AND NEW.position IS OLD.position
        AND NEW.machine IS OLD.machine
        AND NEW.sequence IS OLD.sequence
        AND NEW.hlc IS OLD.hlc
        AND NEW.task IS OLD.task
        AND NEW.payload = '{"group":"tombstone","task":"'
            || substr(lower(hex(OLD.task)), 1, 8) || '-'
            || substr(lower(hex(OLD.task)), 9, 4) || '-'
            || substr(lower(hex(OLD.task)), 13, 4) || '-'
            || substr(lower(hex(OLD.task)), 17, 4) || '-'
            || substr(lower(hex(OLD.task)), 21, 12) || '"}'
    )
    BEGIN
        SELECT RAISE(ABORT, 'events are append-only');
    END;
    "#,
    // 15: the Account that started a deleted Task another Account shared
    // with this one, NULL for one this Account started, so Storage offers
    // "Remove from the server" for the Tasks it may (ADR 0095). Filled in
    // when the projections rebuild.
    "ALTER TABLE deleted_tasks ADD COLUMN owner BLOB;",
    // 16: several Accounts on one Machine (ADR 0097).
    //
    // `streams` is this Machine's own runs of events, one Machine id each:
    // one per Account it signed in to, `account` NULL for the one of This
    // Machine only, which never reaches a server. A stream the Machine
    // signed out of is `retired` and never written again. The store seeds
    // it with `meta.machine` as This Machine only when it opens.
    //
    // `sources` is, for every other Machine whose events came down from a
    // server, which of this Machine's Accounts they came through. Like
    // `streams`, it never rebuilds from the log.
    //
    // `homes` is the Account each Task, Project, Automation, Skill and Run
    // lives in, by `event_scopes` kind, NULL for This Machine only: the
    // Account of the stream that wrote its first event, or for a Skill its
    // latest save. `picks` is the Account a Task whose conversation hasn't
    // started goes to with its first message, NULL for This Machine only.
    // Both are filled in when the projections rebuild.
    //
    // `removals` is each thing a Sync server removed for good, or that this
    // Machine moved out of an Account, by Account, so a move back is
    // refused. It never rebuilds.
    //
    // An event may now also turn into the bare tombstone, for an event in
    // no Task. And an event may be deleted, but only while its Machine is
    // in `forgetting`, which `Store::forget_account` fills and empties in
    // its own transaction: signing out drops the Account's events.
    r#"
    CREATE TABLE streams (
        machine BLOB PRIMARY KEY,
        account BLOB,
        retired INTEGER NOT NULL DEFAULT 0
    ) STRICT;
    CREATE UNIQUE INDEX one_live_stream_per_account
        ON streams (coalesce(account, x'')) WHERE retired = 0;

    CREATE TABLE sources (
        machine BLOB PRIMARY KEY,
        account BLOB NOT NULL
    ) STRICT;
    CREATE INDEX sources_of_account ON sources (account, machine);

    CREATE TABLE homes (
        kind INTEGER NOT NULL,
        id BLOB NOT NULL,
        account BLOB,
        PRIMARY KEY (kind, id)
    ) STRICT;

    CREATE TABLE picks (
        task BLOB PRIMARY KEY,
        account BLOB
    ) STRICT;

    CREATE TABLE removals (
        account BLOB NOT NULL,
        kind INTEGER NOT NULL,
        id BLOB NOT NULL,
        PRIMARY KEY (account, kind, id)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE forgetting (
        machine BLOB PRIMARY KEY
    ) STRICT;

    DROP TRIGGER events_are_never_updated;
    CREATE TRIGGER events_are_never_updated BEFORE UPDATE ON events
    WHEN NOT (
        NEW.position IS OLD.position
        AND NEW.machine IS OLD.machine
        AND NEW.sequence IS OLD.sequence
        AND NEW.hlc IS OLD.hlc
        AND NEW.task IS OLD.task
        AND (
            NEW.payload = '{"group":"tombstone"}'
            OR (
                OLD.task IS NOT NULL
                AND NEW.payload = '{"group":"tombstone","task":"'
                    || substr(lower(hex(OLD.task)), 1, 8) || '-'
                    || substr(lower(hex(OLD.task)), 9, 4) || '-'
                    || substr(lower(hex(OLD.task)), 13, 4) || '-'
                    || substr(lower(hex(OLD.task)), 17, 4) || '-'
                    || substr(lower(hex(OLD.task)), 21, 12) || '"}'
            )
        )
    )
    BEGIN
        SELECT RAISE(ABORT, 'events are append-only');
    END;

    DROP TRIGGER events_are_never_deleted;
    CREATE TRIGGER events_are_never_deleted BEFORE DELETE ON events
    WHEN NOT EXISTS (SELECT 1 FROM forgetting WHERE machine = OLD.machine)
    BEGIN
        SELECT RAISE(ABORT, 'events are append-only');
    END;
    "#,
    // 17: end-to-end encryption of what a Machine sends a Sync server
    // (ADR 0098). Nothing here but `tasks.epoch` rebuilds from the log, and
    // none of it ever replicates.
    //
    // `events.seal` names the key this Machine encrypts one of its own
    // events with, decided when it wrote the event: `task:<epoch>`,
    // `project:<id>` or `account`. It never changes after, so encrypting the
    // event again gives the same bytes (ADR 0073). NULL for an event that
    // came from another Machine, or one written before this version.
    //
    // `tasks.epoch` is how many removals of a Collaborator the fold took in
    // the Task: the epoch of the Task's key now. `collaborators.public_key`
    // is the key the invitation pinned, NULL for one that pinned none. Both
    // are filled in when the projections rebuild.
    //
    // `sealed_keys` holds, for one of this Machine's own invitations or
    // removals, the Task keys it carries sealed to each Account. Sealing is
    // random, so they are sealed once, as the event is written, and sent
    // from here every time.
    //
    // `task_keys` is the secret table: the keys of Tasks other Accounts
    // started, as their invitations and removals sealed them to `account`.
    //
    // `pending_events` holds events a pull brought that this Machine can't
    // decrypt yet, as the envelope came, until the key arrives. `own` is 1
    // for one of the Account's own Machines, whose run of numbers it holds.
    r"
    ALTER TABLE events ADD COLUMN seal TEXT;
    ALTER TABLE tasks ADD COLUMN epoch INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE collaborators ADD COLUMN public_key TEXT;

    CREATE TABLE sealed_keys (
        machine BLOB NOT NULL,
        sequence INTEGER NOT NULL,
        account BLOB NOT NULL,
        epoch INTEGER NOT NULL,
        key TEXT NOT NULL,
        PRIMARY KEY (machine, sequence, account, epoch)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE task_keys (
        account BLOB NOT NULL,
        task BLOB NOT NULL,
        epoch INTEGER NOT NULL,
        key TEXT NOT NULL,
        PRIMARY KEY (account, task, epoch)
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE pending_events (
        id INTEGER PRIMARY KEY,
        account BLOB NOT NULL,
        own INTEGER NOT NULL,
        machine BLOB NOT NULL,
        sequence INTEGER NOT NULL,
        scope BLOB,
        envelope TEXT NOT NULL,
        UNIQUE (account, machine, sequence)
    ) STRICT;
    ",
    // 18: encrypted blobs (ADR 0098). `name` is the hash of the encrypted
    // bytes the server keeps and `key` the blob's own key, both NULL for a
    // file an event names without them, which is left out. `project_blobs`
    // keeps every version of a Project's files the log stored, so a merge
    // finds the blob of the version it starts from. All of it rebuilds from
    // the log.
    r"
    ALTER TABLE scratch_files ADD COLUMN name BLOB;
    ALTER TABLE scratch_files ADD COLUMN key BLOB;
    ALTER TABLE session_parts ADD COLUMN name BLOB;
    ALTER TABLE session_parts ADD COLUMN key BLOB;
    ALTER TABLE project_files ADD COLUMN name BLOB;
    ALTER TABLE project_files ADD COLUMN key BLOB;

    CREATE TABLE project_blobs (
        project BLOB NOT NULL,
        hash BLOB NOT NULL,
        size INTEGER NOT NULL,
        name BLOB NOT NULL,
        key BLOB NOT NULL,
        PRIMARY KEY (project, hash)
    ) STRICT, WITHOUT ROWID;
    ",
    // 19: where a moved thing lives (ADR 0097). Another Machine's move
    // brings a thing twice, its originals through one Account and its copy
    // through another, both starting with the same event. `home_arrivals`
    // keeps, for each thing and Account, the log position of the first of
    // its starting events that came through it (`account` x'' for This
    // Machine only), and `homes` names the Account that arrived last.
    // Filled in when the projections rebuild.
    r"
    CREATE TABLE home_arrivals (
        kind INTEGER NOT NULL,
        id BLOB NOT NULL,
        account BLOB NOT NULL,
        position INTEGER NOT NULL,
        PRIMARY KEY (kind, id, account)
    ) STRICT, WITHOUT ROWID;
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
