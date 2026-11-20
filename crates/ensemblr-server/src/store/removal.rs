//! Removing a Task, or any other thing, from the server for good
//! (ADR 0079, 0095, 0097). The server finds what to remove by the envelope's
//! Task and scope, never by reading a payload.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_base::AccountId;
use ensemblr_sync::wire::{Held, Removed, WireEvent};
use rusqlite::{
    Connection, OptionalExtension as _, Transaction, TransactionBehavior, params, params_from_iter,
};
use uuid::Uuid;

use super::blobs::usage;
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
    /// Whether `account` removed `task` already, as its remover: asking
    /// again changes nothing.
    pub(crate) fn removed_task(&self, account: AccountId, task: Uuid) -> Result<bool, StoreError> {
        removed_by(&self.lock(), account, task)
    }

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
        let (removed, for_nothing) = remove(&transaction, account, task, now)?;
        if for_nothing && over(&transaction, account, limit)? {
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
        let mut freed = Vec::new();
        let mut accounts = BTreeSet::new();
        let mut any_for_nothing = false;
        for scope in scopes {
            let task = *scope;
            let for_nothing = if is_task(&transaction, account, task)? {
                if !may_remove(&transaction, account, task)? {
                    return Ok(ScopesRemoval::NotAllowed);
                }
                let (removal, for_nothing) = remove(&transaction, account, task, now)?;
                if let Removal::Removed {
                    freed: more,
                    accounts: concerned,
                } = removal
                {
                    freed.extend(more);
                    accounts.extend(concerned);
                }
                for_nothing
            } else {
                let (more, for_nothing) = remove_scope(&transaction, account, *scope, now)?;
                freed.extend(more);
                accounts.insert(account);
                for_nothing
            };
            any_for_nothing |= for_nothing;
        }
        if any_for_nothing && over(&transaction, account, limit)? {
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

/// Whether `account` is over `limit`. A removal that recorded a new row for
/// a scope it freed nothing of is refused then; a scope it frees held data
/// of, or one it removed already, goes through at the limit (ADR 0202).
fn over(transaction: &Transaction<'_>, account: AccountId, limit: u64) -> Result<bool, StoreError> {
    Ok(usage(transaction, &account.to_string())? > limit)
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
/// remembers that it was, so its later events come in as tombstones. Says
/// too whether it recorded a new removal row while freeing nothing.
fn remove_scope(
    transaction: &Transaction<'_>,
    account: AccountId,
    scope: Uuid,
    now: i64,
) -> Result<(Freed, bool), StoreError> {
    let (account, scope) = (account.to_string(), scope.to_string());
    let hashes = named_hashes(transaction, &account, "e.scope = ?2", &scope)?;
    let tombstoned = tombstone_events(
        transaction,
        "account = ?1 AND scope = ?2",
        &[&account, &scope],
    )?;
    transaction.execute(
        "INSERT OR IGNORE INTO removed_scopes (account, scope, removed) VALUES (?1, ?2, ?3)",
        params![account, scope, now],
    )?;
    let recorded = record_removal(transaction, &account, &scope)?;
    let freed = drop_unnamed_blobs(transaction, &account, hashes)?;
    Ok((freed, recorded && tombstoned == 0))
}

/// Turns the events `condition` selects, which takes `values` as `?1`...,
/// into tombstones: no payload, no blobs, no invitation and no keys. What
/// they were charged for those comes off their Accounts' limits; each keeps
/// the charge of its row and key (ADR 0202). Answers how many it turned.
fn tombstone_events(
    transaction: &Transaction<'_>,
    condition: &str,
    values: &[&str],
) -> Result<usize, StoreError> {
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
    Ok(transaction.execute(
        &format!(
            "UPDATE events SET payload = '', tombstoned = 1, invites = NULL, removes = NULL,
                               sealed = NULL
             WHERE ({condition}) AND tombstoned = 0"
        ),
        params_from_iter(values),
    )?)
}

/// Lists `scope` among the removals `account` is told of, once while it
/// stays removed. Answers whether that took a new row.
fn record_removal(
    transaction: &Transaction<'_>,
    account: &str,
    scope: &str,
) -> Result<bool, StoreError> {
    Ok(transaction.execute(
        "INSERT INTO removals (account, scope)
         SELECT ?1, ?2 WHERE NOT EXISTS
             (SELECT 1 FROM removals WHERE account = ?1 AND scope = ?2 AND through IS NULL)",
        params![account, scope],
    )? > 0)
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
    if removed_by(transaction, account, task)? {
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

/// Whether `account` removed `task` already, as its remover.
fn removed_by(connection: &Connection, account: AccountId, task: Uuid) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM removed_tasks
                        WHERE task = ?1 AND account = ?2 AND remover = 1)",
        params![task.to_string(), account.to_string()],
        |row| row.get(0),
    )?)
}

/// Removes `task` for `remover` and the Accounts it concerns. Says too
/// whether it recorded a new removal row of `remover`'s while it tombstoned
/// no event and deleted no copy, so freed nothing held.
pub(super) fn remove(
    transaction: &Transaction<'_>,
    remover: AccountId,
    task: Uuid,
    now: i64,
) -> Result<(Removal, bool), StoreError> {
    let text = task.to_string();
    let accounts = concerned(transaction, remover, &text)?;
    let mut hashes = BTreeMap::<String, BTreeSet<String>>::new();
    for account in &accounts {
        hashes.insert(
            account.clone(),
            named_hashes(transaction, account, "e.task = ?2 OR e.scope = ?2", &text)?,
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
    let mut emptied = tombstone_events(
        transaction,
        &format!("(task = ?1 OR scope = ?1) AND account IN ({members})"),
        &values,
    )?;
    let recorded = record_removals(transaction, remover, &accounts, &text, now)?;
    delete_shares_and_turns(transaction, remover, &accounts, &text)?;
    emptied += delete_copies(transaction, &accounts, &text, &mut hashes)?;
    let mut freed = Vec::new();
    for (account, held) in hashes {
        freed.extend(drop_unnamed_blobs(transaction, &account, held)?);
    }
    let accounts = accounts
        .iter()
        .map(|account| parse_id(account))
        .collect::<Result<_, _>>()?;
    Ok((
        Removal::Removed { freed, accounts },
        recorded && emptied == 0,
    ))
}

/// Writes each concerned Account's removal row; whether `remover`'s own was
/// new.
fn record_removals(
    transaction: &Transaction<'_>,
    remover: AccountId,
    accounts: &BTreeSet<String>,
    text: &str,
    now: i64,
) -> Result<bool, StoreError> {
    let mut recorded = false;
    for account in accounts {
        transaction.execute(
            "INSERT OR IGNORE INTO removed_tasks (task, account, removed, remover)
             VALUES (?1, ?2, ?3, ?4)",
            params![text, account, now, *account == remover.to_string()],
        )?;
        let new_row = record_removal(transaction, account, text)?;
        recorded |= new_row && *account == remover.to_string();
    }
    Ok(recorded)
}

/// Drops `remover`'s sharing row of the Task and every concerned Account's
/// turns of it.
fn delete_shares_and_turns(
    transaction: &Transaction<'_>,
    remover: AccountId,
    accounts: &BTreeSet<String>,
    text: &str,
) -> Result<(), StoreError> {
    let shared = transaction.execute(
        "DELETE FROM shared_tasks WHERE task = ?1 AND owner = ?2",
        params![text, remover.to_string()],
    )?;
    if shared > 0 {
        transaction.execute("DELETE FROM share_cursors WHERE task = ?1", [text])?;
    }
    for account in accounts {
        transaction.execute(
            "DELETE FROM turns WHERE task = ?1 AND account = ?2",
            params![text, account],
        )?;
    }
    Ok(())
}

/// Only the Accounts the Task concerns lose their copies of it: adds the
/// copies' blobs to `hashes`, returns how many copies went.
fn delete_copies(
    transaction: &Transaction<'_>,
    accounts: &BTreeSet<String>,
    text: &str,
    hashes: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<usize, StoreError> {
    let mut emptied = 0;
    for account in accounts {
        hashes
            .entry(account.clone())
            .or_default()
            .extend(published_hashes(transaction, account, text)?);
        emptied += transaction.execute(
            "DELETE FROM published_copies WHERE task = ?1 AND account = ?2",
            params![text, account],
        )?;
    }
    Ok(emptied)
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

/// The blobs `account`'s events name that `matching` (over `e`, with
/// `value` as `?2`) picks, the same events the removal tombstones: a
/// Scratch's files and the parts of a transcript.
fn named_hashes(
    transaction: &Transaction<'_>,
    account: &str,
    matching: &str,
    value: &str,
) -> Result<BTreeSet<String>, StoreError> {
    let mut statement = transaction.prepare(&format!(
        "SELECT DISTINCT b.hash FROM event_blobs b JOIN events e ON e.position = b.position
         WHERE e.account = ?1 AND ({matching})"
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
