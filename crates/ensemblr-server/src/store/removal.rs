//! Removing a Task, or any other thing, from the server for good
//! (ADR 0079, 0095, 0097). The server finds what to remove by the envelope's
//! Task and scope, never by reading a payload.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_base::AccountId;
use ensemblr_sync::wire::{Held, Removed, WireEvent};
use rusqlite::{
    OptionalExtension as _, Transaction, TransactionBehavior, params, params_from_iter,
};
use uuid::Uuid;

use super::blobs::{held, usage};
use super::events::EVENT_BLOB_BYTES;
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
    /// Nothing the Account held was freed and its removal rows take it over
    /// its limit. Nothing is removed.
    Full,
}

/// What removing a batch of scopes came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ScopesRemoval {
    /// Every scope is removed, or was already.
    Removed {
        /// The blobs nothing names any more.
        freed: Freed,
        /// The Accounts that hear of it.
        accounts: Vec<AccountId>,
    },
    /// One of the scopes is a Task another Account started. Nothing is
    /// removed.
    NotAllowed,
    /// Nothing the Account held was freed and its removal rows take it over
    /// its limit. Nothing is removed.
    Full,
}

impl Store {
    /// Removes `task` on `account`'s say-so, if it may. See ADR 0095.
    pub(crate) fn remove_task(
        &self,
        account: AccountId,
        task: Uuid,
        limit: u64,
        now: i64,
    ) -> Result<Removal, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !may_remove(&transaction, account, task)? {
            return Ok(Removal::NotAllowed);
        }
        let before = held(&transaction, &account.to_string())?;
        let removed = remove(&transaction, account, task, now)?;
        if over_for_nothing(&transaction, account, before, limit)? {
            return Ok(Removal::Full);
        }
        transaction.commit()?;
        Ok(removed)
    }

    /// Removes `scopes` from `account` for good, on its say-so (ADR 0097):
    /// its events with those scopes become tombstones, and so do the ones
    /// that come later. A scope that is a Task goes the way
    /// [`Store::remove_task`] takes it, whoever may remove it.
    pub(crate) fn remove_scopes(
        &self,
        account: AccountId,
        scopes: &[Uuid],
        limit: u64,
        now: i64,
    ) -> Result<ScopesRemoval, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let before = held(&transaction, &account.to_string())?;
        let mut freed = Vec::new();
        let mut accounts = BTreeSet::new();
        for scope in scopes {
            let task = *scope;
            if is_task(&transaction, account, task)? {
                if !may_remove(&transaction, account, task)? {
                    return Ok(ScopesRemoval::NotAllowed);
                }
                if let Removal::Removed {
                    freed: more,
                    accounts: concerned,
                } = remove(&transaction, account, task, now)?
                {
                    freed.extend(more);
                    accounts.extend(concerned);
                }
            } else {
                freed.extend(remove_scope(&transaction, account, *scope, now)?);
                accounts.insert(account);
            }
        }
        if over_for_nothing(&transaction, account, before, limit)? {
            return Ok(ScopesRemoval::Full);
        }
        transaction.commit()?;
        Ok(ScopesRemoval::Removed {
            freed,
            accounts: accounts.into_iter().collect(),
        })
    }

    /// The scopes removed for `account` after the removal numbered `after`,
    /// at most a thousand, in the order they were removed, each with how
    /// far it reaches (ADR 0133), and the number of the last.
    pub(crate) fn removals_after(
        &self,
        account: AccountId,
        after: u64,
    ) -> Result<(Vec<Removed>, Option<u64>), StoreError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT id, scope, through FROM removals WHERE account = ?1 AND id > ?2
             ORDER BY id LIMIT ?3",
        )?;
        let rows = statement
            .query_map(
                params![
                    account.to_string(),
                    i64::try_from(after).unwrap_or(i64::MAX),
                    MAX_REMOVALS
                ],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        let last = rows
            .last()
            .map(|(id, _, _)| u64::try_from(*id).unwrap_or(0));
        let removals = rows
            .iter()
            .map(|(_, scope, through)| {
                Ok(Removed {
                    scope: parse_id(scope)?,
                    through: through
                        .as_deref()
                        .map(serde_json::from_str)
                        .transpose()
                        .map_err(|error| {
                            StoreError::Corrupt(format!("a removal's reach: {error}"))
                        })?,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        Ok((removals, last))
    }
}

/// Whether a removal freed nothing `account` held, so `before` bytes are
/// still held, while its removal rows leave it over `limit`. Such a removal
/// is refused; one that frees held data goes through at the limit (ADR 0202).
fn over_for_nothing(
    transaction: &Transaction<'_>,
    account: AccountId,
    before: u64,
    limit: u64,
) -> Result<bool, StoreError> {
    let account = account.to_string();
    Ok(held(transaction, &account)? >= before && usage(transaction, &account)? > limit)
}

/// Whether `task` is a Task the server knows `account` has or shares, or
/// removed, rather than some other thing's scope.
fn is_task(
    transaction: &Transaction<'_>,
    account: AccountId,
    task: Uuid,
) -> Result<bool, StoreError> {
    let text = task.to_string();
    Ok(transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM events WHERE account = ?2 AND task = ?1)
             OR EXISTS (SELECT 1 FROM shared_tasks WHERE task = ?1)
             OR EXISTS (SELECT 1 FROM removed_tasks WHERE task = ?1 AND account = ?2)",
        params![text, account.to_string()],
        |row| row.get(0),
    )?)
}

/// Removes `account`'s events with `scope`, which names no Task, and
/// remembers that it was, so its later events come in as tombstones.
fn remove_scope(
    transaction: &Transaction<'_>,
    account: AccountId,
    scope: Uuid,
    now: i64,
) -> Result<Freed, StoreError> {
    let (account, scope) = (account.to_string(), scope.to_string());
    let hashes = named_hashes(transaction, &account, "scope", &scope)?;
    tombstone_events(
        transaction,
        "account = ?1 AND scope = ?2",
        &[&account, &scope],
    )?;
    transaction.execute(
        "INSERT OR IGNORE INTO removed_scopes (account, scope, removed) VALUES (?1, ?2, ?3)",
        params![account, scope, now],
    )?;
    record_removal(transaction, &account, &scope)?;
    drop_unnamed_blobs(transaction, &account, hashes)
}

/// Turns the events `condition` selects, which takes `values` as `?1`...,
/// into tombstones: no payload, no blobs, no invitation and no keys. What
/// they were charged for those comes off their Accounts' limits; each keeps
/// the charge of its row and key (ADR 0202).
fn tombstone_events(
    transaction: &Transaction<'_>,
    condition: &str,
    values: &[&str],
) -> Result<(), StoreError> {
    transaction.execute(
        &format!(
            "UPDATE event_heads SET bytes = max(0, event_heads.bytes - freed.charged)
             FROM (SELECT account, machine,
                          SUM(length(CAST(payload AS BLOB))
                              + coalesce(length(CAST(sealed AS BLOB)), 0)
                              + {EVENT_BLOB_BYTES} * (SELECT count(*) FROM event_blobs b
                                                      WHERE b.position = events.position))
                              AS charged
                   FROM events
                   WHERE ({condition}) AND tombstoned = 0 GROUP BY account, machine) AS freed
             WHERE event_heads.account = freed.account AND event_heads.machine = freed.machine"
        ),
        params_from_iter(values),
    )?;
    transaction.execute(
        &format!(
            "DELETE FROM event_blobs
             WHERE position IN (SELECT position FROM events WHERE {condition})"
        ),
        params_from_iter(values),
    )?;
    transaction.execute(
        &format!(
            "UPDATE events SET payload = '', tombstoned = 1, invites = NULL, removes = NULL,
                               sealed = NULL
             WHERE ({condition}) AND tombstoned = 0"
        ),
        params_from_iter(values),
    )?;
    Ok(())
}

/// Lists `scope` among the removals `account` is told of, once while it
/// stays removed.
fn record_removal(
    transaction: &Transaction<'_>,
    account: &str,
    scope: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT INTO removals (account, scope)
         SELECT ?1, ?2 WHERE NOT EXISTS
             (SELECT 1 FROM removals WHERE account = ?1 AND scope = ?2 AND through IS NULL)",
        params![account, scope],
    )?;
    Ok(())
}

/// Takes back into `account` what `event`, a copy a move brought in, is
/// about, if the Account removed it for good (ADR 0133): from now on its
/// events come in as they are, and its removal reaches only the events of
/// it the server holds, up to each Machine's highest number among them.
/// The Machines of the Account read that with the removal, so the copy
/// isn't taken with what it replaces.
pub(super) fn take_back(
    transaction: &Transaction<'_>,
    account: &str,
    event: &WireEvent,
) -> Result<(), StoreError> {
    let mut ids: Vec<String> = [event.task, event.scope]
        .into_iter()
        .flatten()
        .map(|id| id.to_string())
        .collect();
    ids.dedup();
    for id in ids {
        let removed = transaction.execute(
            "DELETE FROM removed_tasks WHERE task = ?1 AND account = ?2",
            params![id, account],
        )? + transaction.execute(
            "DELETE FROM removed_scopes WHERE account = ?1 AND scope = ?2",
            params![account, id],
        )?;
        if removed == 0 {
            continue;
        }
        let mut statement = transaction.prepare(
            "SELECT machine, max(sequence) FROM events
             WHERE account = ?1 AND (task = ?2 OR scope = ?2)
             GROUP BY machine ORDER BY machine",
        )?;
        let through = statement
            .query_map(params![account, id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?
            .map(|row| {
                let (machine, sequence) = row?;
                Ok(Held {
                    machine: parse_id(&machine)?,
                    sequence: u64::try_from(sequence).unwrap_or(0),
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        let through = serde_json::to_string(&through)
            .map_err(|error| StoreError::Corrupt(format!("a removal's reach: {error}")))?;
        transaction.execute(
            "UPDATE removals SET through = ?3
             WHERE account = ?1 AND scope = ?2 AND through IS NULL",
            params![account, id, through],
        )?;
    }
    Ok(())
}

/// Whether `account` may remove `task`: the Account that removed it
/// already, else the one the server knows as the shared Task's starter, else
/// the one that holds its `Created` event. A Task the server holds no event
/// of may be removed by anyone, so the removal is recorded before the events
/// arrive, unless another Account has a Published copy of it. A removal
/// reaches only `account`'s own events and those of the Accounts sharing the
/// Task with it ([`concerned`]), so what an Account claims to have started
/// never lets it touch another Account's.
fn may_remove(
    transaction: &Transaction<'_>,
    account: AccountId,
    task: Uuid,
) -> Result<bool, StoreError> {
    let text = task.to_string();
    let removed: bool = transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM removed_tasks
                        WHERE task = ?1 AND account = ?2 AND remover = 1)",
        params![text, account.to_string()],
        |row| row.get(0),
    )?;
    if removed {
        return Ok(true);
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
    task: Uuid,
    now: i64,
) -> Result<Removal, StoreError> {
    let text = task.to_string();
    let accounts = concerned(transaction, remover, &text)?;
    let mut hashes = BTreeMap::<String, BTreeSet<String>>::new();
    for account in &accounts {
        hashes.insert(
            account.clone(),
            named_hashes(transaction, account, "task", &text)?,
        );
    }
    // A Task's scope is its id, so the events that name it as their scope
    // go with the ones that name it as their Task. Only the concerned
    // Accounts' events do.
    let members = (2..accounts.len() + 2)
        .map(|place| format!("?{place}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut values: Vec<&str> = vec![&text];
    values.extend(accounts.iter().map(String::as_str));
    tombstone_events(
        transaction,
        &format!("(task = ?1 OR scope = ?1) AND account IN ({members})"),
        &values,
    )?;
    for account in &accounts {
        transaction.execute(
            "INSERT OR IGNORE INTO removed_tasks (task, account, removed, remover)
             VALUES (?1, ?2, ?3, ?4)",
            params![text, account, now, *account == remover.to_string()],
        )?;
        record_removal(transaction, account, &text)?;
    }
    let shared = transaction.execute(
        "DELETE FROM shared_tasks WHERE task = ?1 AND owner = ?2",
        params![text, remover.to_string()],
    )?;
    if shared > 0 {
        transaction.execute("DELETE FROM share_cursors WHERE task = ?1", [&text])?;
    }
    for account in &accounts {
        transaction.execute(
            "DELETE FROM turns WHERE task = ?1 AND account = ?2",
            params![text, account],
        )?;
    }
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

/// The Accounts a removal of `task` by `remover` concerns, which hear of it
/// and lose their events and copies of it: the remover, and, when the
/// remover is the Account the server knows as the Task's starter, every
/// Collaborator under its sharing rows, those removed from it too, for their
/// Machines hold its events. An Account that only claims to have started a
/// Task concerns itself alone.
fn concerned(
    transaction: &Transaction<'_>,
    remover: AccountId,
    task: &str,
) -> Result<BTreeSet<String>, StoreError> {
    let mut accounts = BTreeSet::from([remover.to_string()]);
    let mut statement = transaction.prepare(
        "SELECT c.account FROM collaborators c JOIN shared_tasks s ON s.task = c.task
         WHERE c.task = ?1 AND s.owner = ?2",
    )?;
    let members = statement
        .query_map(params![task, remover.to_string()], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    accounts.extend(members);
    Ok(accounts)
}

/// The blobs `account`'s events name whose `column` (`task` or `scope`) is
/// `value`: its Scratch's files and the parts of its transcript.
fn named_hashes(
    transaction: &Transaction<'_>,
    account: &str,
    column: &str,
    value: &str,
) -> Result<BTreeSet<String>, StoreError> {
    let mut statement = transaction.prepare(&format!(
        "SELECT DISTINCT b.hash FROM event_blobs b JOIN events e ON e.position = b.position
         WHERE e.account = ?1 AND e.{column} = ?2"
    ))?;
    Ok(statement
        .query_map([account, value], |row| row.get::<_, String>(0))?
        .collect::<Result<BTreeSet<_>, _>>()?)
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
