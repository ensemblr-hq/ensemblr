//! The database schema and its migrations, tracked in `user_version`.

use rusqlite::Connection;

use super::StoreError;

/// Each migration, in order. Migration `n` brings `user_version` from `n`
/// to `n + 1`. Never change one that has shipped; add another.
///
/// Times are milliseconds since the Unix epoch. Ids are hyphenated UUIDs.
/// Codes and tokens are kept only as their SHA-256.
const MIGRATIONS: &[&str] = &["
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
"];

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

    use super::{check_current, latest_version, migrate};
    use crate::store::StoreError;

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
    fn a_new_database_gets_the_latest_schema() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        migrate(&mut connection).unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, latest_version());
    }

    #[test]
    fn a_database_from_a_newer_server_is_refused() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();
        let error = migrate(&mut connection).unwrap_err();
        assert!(matches!(error, StoreError::NewerSchema { .. }));
    }
}
