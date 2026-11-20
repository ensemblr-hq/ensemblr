//! Published copies, the sessions that read them, and the blobs they keep
//! alive (ADR 0095).

use ensemblr_base::{AccountId, EmailAddress};
use ensemblr_event::BlobHash;
use rusqlite::{Connection, OptionalExtension as _, Transaction, TransactionBehavior, params};
use uuid::Uuid;

use super::blobs::usage;
use super::events::{EVENT_BLOB_BYTES, EVENT_ROW_BYTES};
use super::{Store, StoreError, parse_id, spend_code};
use crate::blobs::BlobFiles;
use crate::secret::Hash;
use crate::store::SignInOutcome;

/// The blobs a change left no copy and no event naming, whose rows are
/// gone and whose files should follow.
pub(crate) type Freed = Vec<(AccountId, BlobHash)>;

/// A copy to keep.
#[derive(Debug)]
pub(crate) struct NewCopy {
    pub(crate) id: String,
    pub(crate) account: AccountId,
    pub(crate) task: Uuid,
    /// The encrypted page, which the server can't read.
    pub(crate) document: Vec<u8>,
    /// The blob of each of the copy's files that has bytes, by its number.
    pub(crate) blobs: Vec<(u32, BlobHash)>,
    pub(crate) now: i64,
}

/// What publishing came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Publishing {
    /// The copy is kept.
    Made,
    /// The Task was removed from the server for good.
    TaskRemoved,
    /// A copy with this id is already kept.
    Taken,
    /// The Account holds no blob for the file with this number.
    MissingBlob(u32),
    /// The document would take the Account over its limit.
    Full,
}

/// A copy as the Account lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PublishedCopyRow {
    pub(crate) id: String,
    pub(crate) published: i64,
}

/// A copy as the server's CLI lists it: no title, which the server can't
/// read anyway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopySummary {
    /// The copy's id.
    pub id: String,
    /// The address of the Account that published it.
    pub email: String,
    /// When it was published, in milliseconds since the Unix epoch.
    pub published: i64,
}

/// What a visitor's sign-in found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WebSignIn {
    /// No code is waiting: it expired, was burned, used or never sent.
    NoCode,
    /// The code is wrong.
    WrongCode,
    /// The address has no Account.
    NoAccount,
    /// Signed in.
    SignedIn,
}

impl Store {
    /// Keeps `copy` unless the Task is removed, its id is taken, a file's
    /// blob isn't held, or the document would take the Account past `limit`
    /// bytes.
    pub(crate) fn publish(&self, copy: &NewCopy, limit: u64) -> Result<Publishing, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (account, task) = (copy.account.to_string(), copy.task.to_string());
        if transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM removed_tasks WHERE task = ?1 AND account = ?2)",
            [&task, &account],
            |row| row.get::<_, bool>(0),
        )? {
            return Ok(Publishing::TaskRemoved);
        }
        if transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM published_copies WHERE id = ?1)",
            [&copy.id],
            |row| row.get::<_, bool>(0),
        )? {
            return Ok(Publishing::Taken);
        }
        for (number, hash) in &copy.blobs {
            let held = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM blobs WHERE account = ?1 AND hash = ?2)",
                [&account, &hash.to_string()],
                |row| row.get::<_, bool>(0),
            )?;
            if !held {
                return Ok(Publishing::MissingBlob(*number));
            }
        }
        let size = u64::try_from(copy.document.len())
            .unwrap_or(u64::MAX)
            .saturating_add(EVENT_ROW_BYTES)
            .saturating_add(
                EVENT_BLOB_BYTES
                    .saturating_mul(u64::try_from(copy.blobs.len()).unwrap_or(u64::MAX)),
            );
        if usage(&transaction, &account)?.saturating_add(size) > limit {
            return Ok(Publishing::Full);
        }
        transaction.execute(
            "INSERT INTO published_copies (id, account, task, published, document)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![copy.id, account, task, copy.now, copy.document],
        )?;
        for (number, hash) in &copy.blobs {
            transaction.execute(
                "INSERT INTO published_files (copy, number, hash) VALUES (?1, ?2, ?3)",
                params![copy.id, number, hash.to_string()],
            )?;
        }
        transaction.commit()?;
        Ok(Publishing::Made)
    }

    /// `account`'s copies of `task`, newest first.
    pub(crate) fn copies_of(
        &self,
        account: AccountId,
        task: Uuid,
    ) -> Result<Vec<PublishedCopyRow>, StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT id, published FROM published_copies
             WHERE account = ?1 AND task = ?2 ORDER BY published DESC, rowid DESC",
        )?;
        let rows = statement
            .query_map([account.to_string(), task.to_string()], |row| {
                Ok(PublishedCopyRow {
                    id: row.get(0)?,
                    published: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Removes the copy `id`, if it is `account`'s, or anyone's when
    /// `account` is `None`, with the blobs nothing names any more. `None`
    /// says there was no such copy.
    pub(crate) fn unpublish(
        &self,
        account: Option<AccountId>,
        id: &str,
    ) -> Result<Option<Freed>, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let owner: Option<String> = transaction
            .query_row(
                "SELECT account FROM published_copies WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(owner) = owner else {
            return Ok(None);
        };
        if account.is_some_and(|account| account.to_string() != owner) {
            return Ok(None);
        }
        let hashes = copy_hashes(&transaction, id)?;
        transaction.execute("DELETE FROM published_copies WHERE id = ?1", [id])?;
        let freed = drop_unnamed_blobs(&transaction, &owner, hashes)?;
        transaction.commit()?;
        Ok(Some(freed))
    }

    /// Whether a copy `id` is kept.
    pub(crate) fn copy_exists(&self, id: &str) -> Result<bool, StoreError> {
        Ok(self.lock().query_row(
            "SELECT EXISTS (SELECT 1 FROM published_copies WHERE id = ?1)",
            [id],
            |row| row.get(0),
        )?)
    }

    /// The encrypted page of the copy `id`.
    pub(crate) fn copy_document(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self
            .lock()
            .query_row(
                "SELECT document FROM published_copies WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// The Account and the blob of file `number` of the copy `id`.
    pub(crate) fn copy_file(
        &self,
        id: &str,
        number: u32,
    ) -> Result<Option<(AccountId, BlobHash)>, StoreError> {
        let found: Option<(String, String)> = self
            .lock()
            .query_row(
                "SELECT c.account, f.hash FROM published_files f
                 JOIN published_copies c ON c.id = f.copy
                 WHERE f.copy = ?1 AND f.number = ?2",
                params![id, number],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        found
            .map(|(account, hash)| Ok((parse_id(&account)?, parse_id(&hash)?)))
            .transpose()
    }

    /// Every copy, newest first, for the server's CLI.
    pub(crate) fn all_copies(&self) -> Result<Vec<CopySummary>, StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT c.id, a.email, c.published FROM published_copies c
             JOIN accounts a ON a.id = c.account
             ORDER BY c.published DESC, c.rowid DESC",
        )?;
        let rows = statement
            .query_map([], |row| {
                Ok(CopySummary {
                    id: row.get(0)?,
                    email: row.get(1)?,
                    published: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Removes the files of `freed` that are still unclaimed. The lock is
    /// taken per file and held while that file goes, so a blob recorded
    /// again in the meantime keeps its file and other requests get in
    /// between the files. A file that won't go is logged: the request that
    /// freed it has already done its work.
    pub(crate) fn remove_freed_files(&self, files: &BlobFiles, freed: &[(AccountId, BlobHash)]) {
        for (account, hash) in freed {
            let connection = self.lock();
            let held = connection
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM blobs WHERE account = ?1 AND hash = ?2)",
                    [account.to_string(), hash.to_string()],
                    |row| row.get::<_, bool>(0),
                )
                .unwrap_or(true);
            if held {
                continue;
            }
            if let Err(error) = files.remove(*account, hash) {
                tracing::warn!(%account, %hash, %error, "couldn't remove a blob's file");
            }
        }
    }

    /// Checks the code of a visitor to a Published copy and, if it holds,
    /// keeps a session for the Account of `email` until `expires`.
    pub(crate) fn web_sign_in(
        &self,
        (email, code_hash): (&EmailAddress, &Hash),
        (token_hash, now, expires): (&Hash, i64, i64),
    ) -> Result<WebSignIn, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(refused) = spend_code(&transaction, email, code_hash, now)? {
            transaction.commit()?;
            return Ok(match refused {
                SignInOutcome::WrongCode => WebSignIn::WrongCode,
                _ => WebSignIn::NoCode,
            });
        }
        let account: Option<String> = transaction
            .query_row(
                "SELECT id FROM accounts WHERE email = ?1",
                [email.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        let Some(account) = account else {
            return Ok(WebSignIn::NoAccount);
        };
        transaction.execute("DELETE FROM web_sessions WHERE expires <= ?1", [now])?;
        transaction.execute(
            "INSERT INTO web_sessions (token_hash, account, created, expires)
             VALUES (?1, ?2, ?3, ?4)",
            params![token_hash.as_slice(), account, now, expires],
        )?;
        transaction.execute("DELETE FROM codes WHERE email = ?1", [email.as_str()])?;
        transaction.commit()?;
        Ok(WebSignIn::SignedIn)
    }

    /// Whether the session with `token_hash` is still good at `now`.
    pub(crate) fn web_session_active(
        &self,
        token_hash: &Hash,
        now: i64,
    ) -> Result<bool, StoreError> {
        Ok(self
            .lock()
            .query_row(
                "SELECT 1 FROM web_sessions WHERE token_hash = ?1 AND expires > ?2",
                params![token_hash.as_slice(), now],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }
}

/// The blobs the copy `id` names.
fn copy_hashes(connection: &Connection, id: &str) -> Result<Vec<String>, StoreError> {
    let mut statement = connection.prepare("SELECT hash FROM published_files WHERE copy = ?1")?;
    Ok(statement
        .query_map([id], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?)
}

/// Deletes the rows of `account`'s blobs among `hashes` that no event of the
/// Account and no copy of it names, and says which went. An event names a
/// blob when its envelope lists it (`event_blobs`), which a tombstone's
/// doesn't.
pub(super) fn drop_unnamed_blobs(
    transaction: &Transaction<'_>,
    account: &str,
    hashes: impl IntoIterator<Item = String>,
) -> Result<Freed, StoreError> {
    let mut freed = Vec::new();
    for hash in hashes {
        let named: bool = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM published_files f JOIN published_copies c ON c.id = f.copy
                            WHERE c.account = ?1 AND f.hash = ?2)
                 OR EXISTS (SELECT 1 FROM event_blobs WHERE account = ?1 AND hash = ?2)",
            [account, &hash],
            |row| row.get(0),
        )?;
        if named {
            continue;
        }
        let gone = transaction.execute(
            "DELETE FROM blobs WHERE account = ?1 AND hash = ?2",
            [account, &hash],
        )?;
        if gone > 0 {
            freed.push((parse_id(account)?, parse_id(&hash)?));
        }
    }
    Ok(freed)
}
