//! What each Account holds of its blobs. The bytes are files (see
//! `crate::blobs`); the database says which an Account has and how big
//! they are (ADR 0074).

use ensemblr_base::AccountId;
use ensemblr_event::BlobHash;
use rusqlite::{Connection, OptionalExtension as _, TransactionBehavior, params};

use super::events::{EVENT_BLOB_BYTES, EVENT_ROW_BYTES};
use super::{Store, StoreError};

/// What recording a blob came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Recorded {
    /// The Account holds it now, or already did.
    Held,
    /// Holding it would take the Account over its limit.
    Full {
        /// How many bytes the Account holds.
        used: u64,
    },
}

/// The least a blob is charged: one 4 KiB block, what its file takes on
/// disk however few its bytes, so tiny blobs can't fill the disk.
const BLOB_FILE_BYTES: u64 = 4096;

/// What a blob of `size` bytes is charged against its Account's limit.
fn blob_charge(size: u64) -> u64 {
    size.max(BLOB_FILE_BYTES)
}

/// What `account` holds against its limit: [`held`] plus a row's bytes for
/// each removal it recorded.
pub(super) fn usage(connection: &Connection, account: &str) -> Result<u64, StoreError> {
    let removals: i64 = connection.query_row(
        "SELECT count(*) FROM removals WHERE account = ?1",
        [account],
        |row| row.get(0),
    )?;
    Ok(held(connection, account)?
        .saturating_add(EVENT_ROW_BYTES.saturating_mul(u64::try_from(removals).unwrap_or(0))))
}

/// The bytes `account` holds that a removal can free: what its blobs are
/// charged ([`blob_charge`]), the lengths of the documents of its Published copies plus a row's
/// bytes for each copy and a blob's for each of its files, and the bytes its
/// events' payloads take.
fn held(connection: &Connection, account: &str) -> Result<u64, StoreError> {
    let used: i64 = connection.query_row(
        &format!(
            "SELECT (SELECT COALESCE(SUM(max(size, {BLOB_FILE_BYTES})), 0)
                     FROM blobs WHERE account = ?1)
              + (SELECT COALESCE(SUM(length(document)), 0)
                 FROM published_copies WHERE account = ?1)
              + {EVENT_ROW_BYTES} * (SELECT count(*) FROM published_copies WHERE account = ?1)
              + {EVENT_BLOB_BYTES} * (SELECT count(*) FROM published_files f
                 JOIN published_copies c ON c.id = f.copy WHERE c.account = ?1)
              + (SELECT COALESCE(SUM(bytes), 0) FROM event_heads WHERE account = ?1)"
        ),
        [account],
        |row| row.get(0),
    )?;
    Ok(u64::try_from(used).unwrap_or(0))
}

impl Store {
    /// How many bytes `account` holds: its blobs, its Published copies,
    /// its events and its removals.
    pub(crate) fn blob_usage(&self, account: AccountId) -> Result<u64, StoreError> {
        usage(&self.lock(), &account.to_string())
    }

    /// The size of the blob `account` holds under `hash`, if it holds it.
    pub(crate) fn blob_size(
        &self,
        account: AccountId,
        hash: &BlobHash,
    ) -> Result<Option<u64>, StoreError> {
        let size: Option<i64> = self
            .lock()
            .query_row(
                "SELECT size FROM blobs WHERE account = ?1 AND hash = ?2",
                [account.to_string(), hash.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        Ok(size.map(|size| u64::try_from(size).unwrap_or(0)))
    }

    /// Which of `hashes` `account` holds.
    pub(crate) fn blobs_held(
        &self,
        account: AccountId,
        hashes: &[BlobHash],
    ) -> Result<Vec<BlobHash>, StoreError> {
        let connection = self.lock();
        let mut statement =
            connection.prepare("SELECT 1 FROM blobs WHERE account = ?1 AND hash = ?2")?;
        let account = account.to_string();
        let mut held = Vec::new();
        for hash in hashes {
            if statement.exists(params![account, hash.to_string()])? {
                held.push(*hash);
            }
        }
        Ok(held)
    }

    /// Records that `account` holds a blob of `size` bytes under `hash`,
    /// unless that takes it past `limit` bytes. A blob it holds already is
    /// held again with nothing changed.
    pub(crate) fn record_blob(
        &self,
        account: AccountId,
        hash: &BlobHash,
        size: u64,
        limit: u64,
        now: i64,
    ) -> Result<Recorded, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (account, hash) = (account.to_string(), hash.to_string());
        if transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM blobs WHERE account = ?1 AND hash = ?2)",
            [&account, &hash],
            |row| row.get::<_, bool>(0),
        )? {
            return Ok(Recorded::Held);
        }
        let used = usage(&transaction, &account)?;
        if used.saturating_add(blob_charge(size)) > limit {
            return Ok(Recorded::Full { used });
        }
        transaction.execute(
            "INSERT INTO blobs (account, hash, size, created) VALUES (?1, ?2, ?3, ?4)",
            params![account, hash, i64::try_from(size).unwrap_or(i64::MAX), now],
        )?;
        transaction.commit()?;
        Ok(Recorded::Held)
    }

    /// Forgets that `account` holds `hash`, after its file couldn't be
    /// put in place.
    pub(crate) fn forget_blob(
        &self,
        account: AccountId,
        hash: &BlobHash,
    ) -> Result<(), StoreError> {
        self.lock().execute(
            "DELETE FROM blobs WHERE account = ?1 AND hash = ?2",
            [account.to_string(), hash.to_string()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::usage;
    use crate::store::schema::migrate;

    #[test]
    fn usage_counts_a_published_copys_document_bytes() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        connection
            .execute(
                "INSERT INTO accounts (id, email, created) VALUES ('a', 'ada@example.com', 0)",
                [],
            )
            .unwrap();
        // Non-UTF-8 bytes too: the column is a BLOB, so length() is bytes.
        let document: Vec<u8> = [b"hello".as_slice(), &[0xff, 0xfe, 0x00], "é".as_bytes()].concat();
        connection
            .execute(
                "INSERT INTO published_copies (id, account, task, published, document)
                 VALUES ('c', 'a', 't', 0, ?1)",
                [&document],
            )
            .unwrap();
        assert_eq!(document.len(), 10);
        assert_eq!(usage(&connection, "a").unwrap(), 10 + 512);
    }

    #[test]
    fn a_tiny_blob_is_charged_a_block_and_a_big_one_its_bytes() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO accounts (id, email, created) VALUES ('a', 'ada@example.com', 0);
                 INSERT INTO blobs (account, hash, size, created) VALUES ('a', 'tiny', 3, 0);
                 INSERT INTO blobs (account, hash, size, created) VALUES ('a', 'big', 10000, 0);",
            )
            .unwrap();
        assert_eq!(usage(&connection, "a").unwrap(), 4096 + 10_000);
    }

    #[test]
    fn usage_charges_a_copys_files_and_each_removal_a_row() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        connection
            .execute(
                "INSERT INTO accounts (id, email, created) VALUES ('a', 'ada@example.com', 0)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO published_copies (id, account, task, published, document)
                 VALUES ('c', 'a', 't', 0, x'0102030405')",
                [],
            )
            .unwrap();
        for number in 0..2 {
            connection
                .execute(
                    "INSERT INTO published_files (copy, number, hash) VALUES ('c', ?1, 'h')",
                    [number],
                )
                .unwrap();
        }
        assert_eq!(usage(&connection, "a").unwrap(), 5 + 512 + 2 * 128);
        let before = usage(&connection, "a").unwrap();
        connection
            .execute(
                "INSERT INTO removals (account, scope) VALUES ('a', 't2')",
                [],
            )
            .unwrap();
        assert_eq!(usage(&connection, "a").unwrap(), before + 512);
    }
}
