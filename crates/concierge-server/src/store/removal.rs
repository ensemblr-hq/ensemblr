//! Removing a Task from the server for good (ADR 0079, 0095).

use std::collections::{BTreeMap, BTreeSet};

use concierge_core::{AccountId, TaskId};
use concierge_event::{Event, FileContent, FilesEvent, decode_event, tombstone};
use rusqlite::{OptionalExtension as _, Transaction, TransactionBehavior, params};

use super::published::{Freed, drop_unnamed_blobs};
use super::{Store, StoreError, parse_id};

/// The most removals one pull answers with.
const MAX_REMOVALS: i64 = 1000;

/// What removing a Task came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Removal {
    /// The Task is removed, or was already. The blobs nothing names any
    /// more are in `freed`, and `accounts` are those that hear of it.
    Removed {
        freed: Freed,
        accounts: Vec<AccountId>,
    },
    /// Another Account started the Task.
    NotAllowed,
}

impl Store {
    /// Removes `task` on `account`'s say-so, if it may. See ADR 0095.
    pub(crate) fn remove_task(
        &self,
        account: AccountId,
        task: TaskId,
        now: i64,
    ) -> Result<Removal, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !may_remove(&transaction, account, task)? {
            return Ok(Removal::NotAllowed);
        }
        let removed = remove(&transaction, account, task, now)?;
        transaction.commit()?;
        Ok(removed)
    }

    /// The Tasks removed for `account` after the removal numbered `after`,
    /// at most a thousand, in the order they were removed, with the number
    /// of the last.
    pub(crate) fn removals_after(
        &self,
        account: AccountId,
        after: u64,
    ) -> Result<(Vec<TaskId>, Option<u64>), StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT id, task FROM task_removals WHERE account = ?1 AND id > ?2
             ORDER BY id LIMIT ?3",
        )?;
        let rows = statement
            .query_map(
                params![
                    account.to_string(),
                    i64::try_from(after).unwrap_or(i64::MAX),
                    MAX_REMOVALS
                ],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        let through = rows.last().map(|(id, _)| u64::try_from(*id).unwrap_or(0));
        let tasks = rows
            .iter()
            .map(|(_, task)| parse_id(task))
            .collect::<Result<Vec<_>, _>>()?;
        Ok((tasks, through))
    }
}

/// Whether `account` may remove `task`: the Account that removed it
/// already, else the one the server knows as the shared Task's starter,
/// else the one that holds its `Created` event. A Task the server holds no
/// event of may be removed by anyone, so the removal is recorded before the
/// events arrive, unless another Account has a Published copy of it.
fn may_remove(
    transaction: &Transaction<'_>,
    account: AccountId,
    task: TaskId,
) -> Result<bool, StoreError> {
    let text = task.to_string();
    let remover: Option<String> = transaction
        .query_row(
            "SELECT account FROM removed_tasks WHERE task = ?1",
            [&text],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(remover) = remover {
        return Ok(remover == account.to_string());
    }
    let owner: Option<String> = transaction
        .query_row(
            "SELECT owner FROM shared_tasks WHERE task = ?1",
            [&text],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(owner) = owner {
        return Ok(owner == account.to_string());
    }
    let holds_any: bool = transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM events WHERE task = ?1)",
        [&text],
        |row| row.get(0),
    )?;
    if !holds_any {
        let another_copies: bool = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM published_copies WHERE task = ?1 AND account <> ?2)",
            params![text, account.to_string()],
            |row| row.get(0),
        )?;
        return Ok(!another_copies);
    }
    super::events::started(transaction, &account.to_string(), task)
}

pub(super) fn remove(
    transaction: &Transaction<'_>,
    remover: AccountId,
    task: TaskId,
    now: i64,
) -> Result<Removal, StoreError> {
    let text = task.to_string();
    let accounts = concerned(transaction, remover, &text)?;
    let mut hashes = BTreeMap::<String, BTreeSet<String>>::new();
    for account in &accounts {
        hashes.insert(account.clone(), named_hashes(transaction, account, task)?);
    }
    transaction.execute(
        "UPDATE events SET payload = ?2 WHERE task = ?1 AND payload <> ?2",
        params![text, tombstone(task)],
    )?;
    transaction.execute(
        "INSERT OR IGNORE INTO removed_tasks (task, account, removed) VALUES (?1, ?2, ?3)",
        params![text, remover.to_string(), now],
    )?;
    for account in &accounts {
        transaction.execute(
            "INSERT INTO task_removals (account, task)
             SELECT ?1, ?2 WHERE NOT EXISTS
                 (SELECT 1 FROM task_removals WHERE account = ?1 AND task = ?2)",
            params![account, text],
        )?;
    }
    transaction.execute("DELETE FROM shared_tasks WHERE task = ?1", [&text])?;
    transaction.execute("DELETE FROM share_cursors WHERE task = ?1", [&text])?;
    transaction.execute("DELETE FROM turns WHERE task = ?1", [&text])?;
    // Only the Accounts the Task concerns lose their copies of it.
    for account in &accounts {
        hashes
            .entry(account.clone())
            .or_default()
            .extend(published_hashes(transaction, account, &text)?);
        transaction.execute(
            "DELETE FROM published_copies WHERE task = ?1 AND account = ?2",
            params![text, account],
        )?;
    }
    let mut freed = Vec::new();
    for (account, held) in hashes {
        freed.extend(drop_unnamed_blobs(transaction, &account, held)?);
    }
    let accounts = accounts
        .iter()
        .map(|account| parse_id(account))
        .collect::<Result<_, _>>()?;
    Ok(Removal::Removed { freed, accounts })
}

/// The Accounts that hear of the Task's removal: the one removing it, every
/// Account holding events of it, its starter and every Collaborator, those
/// removed from it too, for their Machines hold its events.
fn concerned(
    transaction: &Transaction<'_>,
    remover: AccountId,
    task: &str,
) -> Result<BTreeSet<String>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT DISTINCT account FROM events WHERE task = ?1
         UNION SELECT owner FROM shared_tasks WHERE task = ?1
         UNION SELECT account FROM collaborators WHERE task = ?1",
    )?;
    let mut accounts = statement
        .query_map([task], |row| row.get::<_, String>(0))?
        .collect::<Result<BTreeSet<_>, _>>()?;
    accounts.insert(remover.to_string());
    Ok(accounts)
}

/// The blobs `account`'s `files` events of `task` name: its Scratch's
/// files and the parts of its transcript.
fn named_hashes(
    transaction: &Transaction<'_>,
    account: &str,
    task: TaskId,
) -> Result<BTreeSet<String>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT payload FROM events WHERE account = ?1 AND task = ?2
         AND CASE WHEN json_valid(payload)
             THEN json_extract(payload, '$.group') = 'files' ELSE 0 END",
    )?;
    let payloads = statement
        .query_map(params![account, task.to_string()], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut hashes = BTreeSet::new();
    for payload in payloads {
        if let Ok(Some(event)) = decode_event(&payload) {
            hashes.extend(files_hashes(&event));
        }
    }
    Ok(hashes)
}

/// The blobs a `files` event names: a Scratch's files and the parts of a
/// transcript.
pub(super) fn files_hashes(event: &Event) -> BTreeSet<String> {
    let mut hashes = BTreeSet::new();
    match event {
        Event::Files(FilesEvent::ScratchStored { files, .. }) => {
            hashes.extend(files.iter().filter_map(|file| match &file.content {
                FileContent::Stored(blob) => Some(blob.hash.to_string()),
                _ => None,
            }));
        }
        Event::Files(FilesEvent::SessionStored { blob, .. }) => {
            hashes.insert(blob.hash.to_string());
        }
        _ => {}
    }
    hashes
}

/// Each blob the Published copies `account` made of `task` name.
fn published_hashes(
    transaction: &Transaction<'_>,
    account: &str,
    task: &str,
) -> Result<Vec<String>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT f.hash FROM published_copies c
         JOIN published_files f ON f.copy = c.id WHERE c.task = ?1 AND c.account = ?2",
    )?;
    Ok(statement
        .query_map([task, account], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?)
}
