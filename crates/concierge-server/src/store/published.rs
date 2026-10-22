//! Published copies, the sessions that read them, and the blobs they keep
//! alive (ADR 0095).

use concierge_core::{AccountId, EmailAddress, TaskId};
use concierge_event::BlobHash;
use rusqlite::{Connection, OptionalExtension as _, Transaction, TransactionBehavior, params};

use super::blobs::usage;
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
    pub(crate) task: TaskId,
    pub(crate) title: Option<String>,
    /// The document, as JSON.
    pub(crate) document: String,
    /// The blob each of the copy's files names, by the file's place, and the
    /// file's path for the refusal that names it.
    pub(crate) blobs: Vec<(u32, BlobHash, String)>,
    pub(crate) now: i64,
}

/// What publishing came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Publishing {
    /// The copy is kept.
    Made,
    /// The Task was removed from the server for good.
    TaskRemoved,
    /// The Account holds no blob for the file at this path.
    MissingBlob(String),
    /// The document would take the Account over its limit.
    Full,
}

/// A copy as the Account lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PublishedCopyRow {
    pub(crate) id: String,
    pub(crate) published: i64,
}

/// A copy as its page reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredCopy {
    pub(crate) account: AccountId,
    pub(crate) published: i64,
    pub(crate) document: String,
    /// The blob of each file that has one, by the file's place.
    pub(crate) blobs: Vec<(u32, BlobHash)>,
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
    /// Keeps `copy` unless the Task is removed, a file's blob isn't held,
    /// or the document would take the Account past `limit` bytes.
    pub(crate) fn publish(&self, copy: &NewCopy, limit: u64) -> Result<Publishing, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (account, task) = (copy.account.to_string(), copy.task.to_string());
        if transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM removed_tasks WHERE task = ?1)",
            [&task],
            |row| row.get::<_, bool>(0),
        )? {
            return Ok(Publishing::TaskRemoved);
        }
        for (_, hash, path) in &copy.blobs {
            let held = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM blobs WHERE account = ?1 AND hash = ?2)",
                [&account, &hash.to_string()],
                |row| row.get::<_, bool>(0),
            )?;
            if !held {
                return Ok(Publishing::MissingBlob(path.clone()));
            }
        }
        let size = u64::try_from(copy.document.len()).unwrap_or(u64::MAX);
        if usage(&transaction, &account)?.saturating_add(size) > limit {
            return Ok(Publishing::Full);
        }
        transaction.execute(
            "INSERT INTO published_copies (id, account, task, published, document, title)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![copy.id, account, task, copy.now, copy.document, copy.title],
        )?;
        for (number, hash, _) in &copy.blobs {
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
        task: TaskId,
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

    /// The copy `id`, for its page.
    pub(crate) fn copy_by_id(&self, id: &str) -> Result<Option<StoredCopy>, StoreError> {
        let connection = self.lock();
        let found: Option<(String, i64, String)> = connection
            .query_row(
                "SELECT account, published, document FROM published_copies WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((account, published, document)) = found else {
            return Ok(None);
        };
        let mut statement = connection
            .prepare("SELECT number, hash FROM published_files WHERE copy = ?1 ORDER BY number")?;
        let rows = statement
            .query_map([id], |row| {
                Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let blobs = rows
            .into_iter()
            .map(|(number, hash)| Ok((number, parse_id::<BlobHash>(&hash)?)))
            .collect::<Result<Vec<_>, StoreError>>()?;
        Ok(Some(StoredCopy {
            account: parse_id(&account)?,
            published,
            document,
            blobs,
        }))
    }

    /// Removes the files of `freed` that are still unclaimed. The lock is
    /// held while they go, so a blob recorded again in the meantime keeps
    /// its file. A file that won't go is logged: the request that freed it
    /// has already done its work.
    pub(crate) fn remove_freed_files(&self, files: &BlobFiles, freed: &[(AccountId, BlobHash)]) {
        let connection = self.lock();
        for (account, hash) in freed {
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

/// Deletes the rows of `account`'s blobs among `hashes` that no `files`
/// event of the Account and no copy of it names, and says which went.
///
/// An event names a blob when its payload is in the `files` group and holds
/// the hash's text; that can only over-keep, never delete a blob an event
/// still needs.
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
                 OR EXISTS (SELECT 1 FROM events WHERE account = ?1 AND instr(payload, ?2) > 0
                            AND CASE WHEN json_valid(payload)
                                THEN json_extract(payload, '$.group') = 'files' ELSE 0 END)",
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
