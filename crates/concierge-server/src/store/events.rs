//! The Account's replicated log: events in, events out (ADR 0073).

use std::collections::{BTreeSet, HashMap, HashSet};

use concierge_core::{AccountId, EmailAddress, MachineId, TaskId};
use concierge_event::{Event, TaskEvent, decode_event, tombstone, tombstoned};
use concierge_sync::wire::{SharedEvent, WireEvent};
use rusqlite::{OptionalExtension as _, Transaction, TransactionBehavior, params};

use super::published::{Freed, drop_unnamed_blobs};
use super::removal::files_hashes;
use super::{Store, StoreError, parse_email, parse_id};

/// What storing a batch came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stored {
    /// The batch is held, and nothing in it is missing.
    Held {
        /// The highest sequence the server holds for the Machine now.
        held: u64,
        /// How many events were new.
        added: u64,
        /// Shared Tasks touched by newly stored events, including membership changes.
        tasks: Vec<TaskId>,
        /// Newly invited or removed Accounts, notified even if no longer live.
        changed: Vec<AccountId>,
        /// Blobs whose rows went because their event came as a tombstone,
        /// and whose files should follow.
        freed: Freed,
    },
    /// The server holds an event with that id and other contents.
    Conflict {
        /// The event's sequence number.
        sequence: u64,
    },
    /// The batch skips events the server doesn't hold.
    Gap {
        /// The sequence number the server needs next.
        expected: u64,
        /// The one the batch had instead.
        got: u64,
    },
}

/// What a pull found.
#[derive(Debug)]
pub(crate) struct Pulled {
    pub(crate) events: Vec<WireEvent>,
    pub(crate) more: bool,
    pub(crate) shared: Vec<SharedEvent>,
    pub(crate) shared_through: Option<u64>,
    /// How far the server holds the asking Machine's own events.
    pub(crate) yours: u64,
}

/// An event as the database holds it, with the place the server took it in.
struct Row {
    position: i64,
    event: WireEvent,
}

impl Store {
    /// Stores `events`, which are all `machine`'s, if they follow on from
    /// what the server holds of that Machine. All or nothing.
    pub(crate) fn store_events(
        &self,
        account: AccountId,
        machine: MachineId,
        events: &[WireEvent],
        now: i64,
    ) -> Result<Stored, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let stored = append(&transaction, account, machine, events, now)?;
        // Anything but a held batch rolls back as the transaction drops.
        if matches!(stored, Stored::Held { .. }) {
            transaction.commit()?;
        }
        Ok(stored)
    }

    /// The events of the Account's other Machines past what `holds` says
    /// the asking Machine has, in the order the server took them: at most
    /// `max_events`, and about `max_bytes` of payload, though never fewer
    /// than one event.
    pub(crate) fn pull_events(
        &self,
        account: AccountId,
        asker: MachineId,
        holds: &HashMap<MachineId, u64>,
        shared_applied: Option<u64>,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Pulled, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let account = account.to_string();
        let asker_text = asker.to_string();
        if let Some(applied) = shared_applied {
            transaction.execute(
                "INSERT INTO share_cursors(machine, task, position)
                 SELECT ?1, task, ?3 FROM shared_tasks WHERE owner = ?2 AND since <= ?3
                 UNION ALL SELECT ?1, task, ?3 FROM collaborators WHERE account = ?2 AND invited <= ?3
                 ON CONFLICT(machine, task) DO UPDATE SET position = max(position, excluded.position)",
                params![asker_text, account, i64::try_from(applied).unwrap_or(i64::MAX)],
            )?;
        }
        let others = other_machines_with_events(&transaction, &account, &asker_text)?;
        let mut rows: Vec<Row> = Vec::new();
        let mut cut_short = false;
        for machine in others {
            let held = holds.get(&machine).copied().unwrap_or(0);
            let run = read_run(
                &transaction,
                &account,
                machine,
                held,
                (max_events, max_bytes),
            )?;
            cut_short |= run.cut_short;
            rows.extend(run.rows);
        }
        rows.sort_by_key(|row| row.position);
        let taken = fit(&rows, max_events, max_bytes);
        let more = cut_short || taken < rows.len();
        let own_bytes: usize = rows
            .iter()
            .take(taken)
            .map(|row| row.event.payload.len())
            .sum();
        rows.truncate(taken);
        let shared = read_shared(
            &transaction,
            &account,
            &asker_text,
            max_events.saturating_sub(taken),
            max_bytes.saturating_sub(own_bytes),
            taken == 0,
        )?;
        let more = more || shared.more;
        let yours = highest(&transaction, &account, &asker_text)?;
        transaction.commit()?;
        Ok(Pulled {
            events: rows.into_iter().map(|row| row.event).collect(),
            more,
            yours,
            shared: shared.events,
            shared_through: shared.through,
        })
    }
}

/// One Machine's events past what the asker holds of them.
struct Run {
    rows: Vec<Row>,
    /// Whether the Machine has more than `rows`.
    cut_short: bool,
}

/// The first of `machine`'s events past `held`, as many as could fit in
/// an answer on their own: at most `limit.0` events and about `limit.1`
/// bytes of payload.
fn read_run(
    connection: &rusqlite::Connection,
    account: &str,
    machine: MachineId,
    held: u64,
    limit: (usize, usize),
) -> Result<Run, StoreError> {
    let (max_events, max_bytes) = limit;
    let mut statement = connection.prepare_cached(
        "SELECT position, sequence, hlc, task, payload FROM events
         WHERE account = ?1 AND machine = ?2 AND sequence > ?3
         ORDER BY sequence LIMIT ?4",
    )?;
    let held = i64::try_from(held).unwrap_or(i64::MAX);
    let rows_wanted = i64::try_from(max_events.saturating_add(1)).unwrap_or(i64::MAX);
    let mut found = statement.query(params![account, machine.to_string(), held, rows_wanted])?;
    let (mut rows, mut bytes) = (Vec::new(), 0);
    while let Some(row) = found.next()? {
        // The run is a prefix of what the Machine holds past `held`. Once
        // it alone would fill the answer, the rest can't be in it.
        if rows.len() >= max_events || bytes >= max_bytes {
            return Ok(Run {
                rows,
                cut_short: true,
            });
        }
        let task: Option<String> = row.get(3)?;
        let event = WireEvent {
            machine,
            sequence: u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
            hlc: row.get(2)?,
            task: task.as_deref().map(parse_id).transpose()?,
            payload: row.get(4)?,
        };
        bytes += event.payload.len();
        rows.push(Row {
            position: row.get(0)?,
            event,
        });
    }
    Ok(Run {
        rows,
        cut_short: false,
    })
}

/// How many of `rows`, in order, an answer takes: at most `max_events`
/// and about `max_bytes` of payload, but at least one.
fn fit(rows: &[Row], max_events: usize, max_bytes: usize) -> usize {
    let (mut taken, mut bytes) = (0, 0);
    for row in rows {
        let size = row.event.payload.len();
        if taken >= max_events || (taken > 0 && bytes + size > max_bytes) {
            break;
        }
        bytes += size;
        taken += 1;
    }
    taken
}

/// The Machines other than `asker` that have events in the Account.
fn other_machines_with_events(
    connection: &rusqlite::Connection,
    account: &str,
    asker: &str,
) -> Result<Vec<MachineId>, StoreError> {
    let mut statement = connection
        .prepare("SELECT machine FROM event_heads WHERE account = ?1 AND machine <> ?2")?;
    let machines = statement
        .query_map([account, asker], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    machines.iter().map(|machine| parse_id(machine)).collect()
}

/// The highest sequence number the server holds for `machine`, or 0.
fn highest(
    connection: &rusqlite::Connection,
    account: &str,
    machine: &str,
) -> Result<u64, StoreError> {
    let highest: Option<i64> = connection
        .query_row(
            "SELECT sequence FROM event_heads WHERE account = ?1 AND machine = ?2",
            [account, machine],
            |row| row.get(0),
        )
        .optional()?;
    Ok(highest.map_or(0, |highest| u64::try_from(highest).unwrap_or(0)))
}

/// What the server holds under an event's id, to compare a resent event
/// with.
type Held = (i64, Option<String>, String);

/// What a batch's new events touched beyond the log.
#[derive(Default)]
struct Touched {
    /// Shared Tasks they belong to.
    tasks: HashSet<TaskId>,
    /// Accounts whose membership they changed.
    changed: HashSet<AccountId>,
    /// Blobs the `files` events stored as tombstones named. They go once the
    /// whole batch is in, for a later event of it may name them too.
    candidates: BTreeSet<String>,
}

/// Whether `event`, which the server holds a sequence number of already, is
/// what it holds there: the same contents, or the tombstone its Task was
/// rewritten to, with the same clock reading and Task (ADR 0095).
fn is_same_as_held(
    transaction: &Transaction<'_>,
    (account, machine): (&str, &str),
    event: &WireEvent,
) -> Result<bool, StoreError> {
    let sequence = i64::try_from(event.sequence).unwrap_or(i64::MAX);
    let stored: Option<Held> = transaction
        .query_row(
            "SELECT hlc, task, payload FROM events
             WHERE account = ?1 AND machine = ?2 AND sequence = ?3",
            params![account, machine, sequence],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let task = event.task.map(|task| task.to_string());
    Ok(stored.is_some_and(|stored| {
        let tombstoned_here =
            tombstoned(&stored.2).is_some() && stored.0 == event.hlc && stored.1 == task;
        tombstoned_here || stored == (event.hlc, task, event.payload.clone())
    }))
}

/// Stores `event`, the next of the Machine's. A Task removed from the
/// server for good gets a tombstone in the payload's place, so nothing of it
/// comes back and the Machine's numbers stay unbroken.
fn insert_event(
    transaction: &Transaction<'_>,
    (account, machine): (&str, &str),
    event: &WireEvent,
    now: i64,
    touched: &mut Touched,
) -> Result<(), StoreError> {
    let position = next_position(transaction)?;
    // The Task the payload says it belongs to counts as well as the one the
    // Machine wrote beside it, so a removed Task can't be named around.
    let decoded = decode_event(&event.payload).ok().flatten();
    let named = decoded.as_ref().and_then(Event::task);
    let removed = removed_among(transaction, [event.task, named])?;
    let payload = removed.map_or_else(|| event.payload.clone(), tombstone);
    transaction.execute(
        "INSERT INTO events (position, account, machine, sequence, hlc, task, payload, received)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            position,
            account,
            machine,
            i64::try_from(event.sequence).unwrap_or(i64::MAX),
            event.hlc,
            event.task.map(|task| task.to_string()),
            payload,
            now
        ],
    )?;
    if removed.is_some() {
        // The bytes of a file the tombstone replaces must not outlive it.
        touched
            .candidates
            .extend(decoded.as_ref().map(files_hashes).unwrap_or_default());
    } else if let Some(task) = event.task {
        apply_membership(
            transaction,
            account,
            task,
            &event.payload,
            position,
            &mut touched.changed,
        )?;
        if is_shared(transaction, task)? {
            touched.tasks.insert(task);
        }
    }
    Ok(())
}

fn append(
    transaction: &Transaction<'_>,
    account: AccountId,
    machine: MachineId,
    events: &[WireEvent],
    now: i64,
) -> Result<Stored, StoreError> {
    let (account, machine) = (account.to_string(), machine.to_string());
    let held = highest(transaction, &account, &machine)?;
    let mut next = held + 1;
    let mut added = 0;
    let mut touched = Touched::default();
    for event in events {
        if event.sequence <= held {
            if !is_same_as_held(transaction, (&account, &machine), event)? {
                return Ok(Stored::Conflict {
                    sequence: event.sequence,
                });
            }
        } else if event.sequence == next {
            insert_event(transaction, (&account, &machine), event, now, &mut touched)?;
            next += 1;
            added += 1;
        } else {
            return Ok(Stored::Gap {
                expected: next,
                got: event.sequence,
            });
        }
    }
    let freed = drop_unnamed_blobs(transaction, &account, touched.candidates)?;
    if added > 0 {
        transaction.execute(
            "INSERT INTO event_heads (account, machine, sequence) VALUES (?1, ?2, ?3)
             ON CONFLICT (account, machine) DO UPDATE SET sequence = excluded.sequence",
            params![
                account,
                machine,
                i64::try_from(next - 1).unwrap_or(i64::MAX)
            ],
        )?;
    }
    Ok(Stored::Held {
        held: next - 1,
        added,
        tasks: touched.tasks.into_iter().collect(),
        changed: touched.changed.into_iter().collect(),
        freed,
    })
}

/// The position of the next event, which no event has had: deleting an
/// Account's events must not hand theirs to newer ones behind a cursor.
fn next_position(transaction: &Transaction<'_>) -> Result<i64, StoreError> {
    Ok(transaction.query_row(
        "INSERT INTO event_counter (id, value) VALUES (1, 1)
         ON CONFLICT (id) DO UPDATE SET value = value + 1
         RETURNING value",
        [],
        |row| row.get(0),
    )?)
}

/// The position of the newest event the server has taken, or 0.
fn last_position(connection: &rusqlite::Connection) -> Result<u64, StoreError> {
    let last: Option<i64> = connection
        .query_row("SELECT value FROM event_counter WHERE id = 1", [], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(last.map_or(0, |last| u64::try_from(last).unwrap_or(0)))
}

/// The first of `tasks` that was removed from the server for good.
fn removed_among(
    connection: &rusqlite::Connection,
    tasks: [Option<TaskId>; 2],
) -> Result<Option<TaskId>, StoreError> {
    for task in tasks.into_iter().flatten() {
        if is_removed(connection, task)? {
            return Ok(Some(task));
        }
    }
    Ok(None)
}

/// Whether `task` was removed from the server for good.
fn is_removed(connection: &rusqlite::Connection, task: TaskId) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM removed_tasks WHERE task = ?1)",
        [task.to_string()],
        |row| row.get(0),
    )?)
}

fn is_shared(connection: &rusqlite::Connection, task: TaskId) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM shared_tasks WHERE task = ?1)",
        [task.to_string()],
        |row| row.get(0),
    )?)
}

/// A change to who shares a Task: an invitation (`invited`) or a removal.
struct Membership {
    invited: bool,
    target: AccountId,
    email: EmailAddress,
}

/// The membership change `payload` makes in `task`, if it is one. Decode
/// only membership events. An invalid or inapplicable one remains in the log.
fn membership(payload: &str, task: TaskId) -> Option<Membership> {
    let Ok(Some(Event::Task(decoded))) = decode_event(payload) else {
        return None;
    };
    let (invited, named, target, email) = match decoded {
        TaskEvent::CollaboratorInvited {
            task,
            account,
            email,
        } => (true, task, account, email),
        TaskEvent::CollaboratorRemoved {
            task,
            account,
            email,
        } => (false, task, account, email),
        _ => return None,
    };
    (named == task).then_some(Membership {
        invited,
        target,
        email,
    })
}

fn apply_membership(
    transaction: &Transaction<'_>,
    sender: &str,
    task: TaskId,
    payload: &str,
    position: i64,
    changed: &mut HashSet<AccountId>,
) -> Result<(), StoreError> {
    let Some(change) = membership(payload, task) else {
        return Ok(());
    };
    if change.target.to_string() == sender
        || !may_change_membership(transaction, sender, task, change.invited)?
        || !is_account(transaction, change.target, &change.email)?
    {
        return Ok(());
    }
    let applied = if change.invited {
        invite(transaction, sender, task, change.target, position)?;
        true
    } else {
        transaction.execute(
            "UPDATE collaborators SET removed = ?3 WHERE task = ?1 AND account = ?2 AND removed IS NULL",
            params![task.to_string(), change.target.to_string(), position],
        )? > 0
    };
    if applied {
        changed.insert(change.target);
    }
    Ok(())
}

/// Whether `sender` may invite (`invited`) or remove someone in `task`:
/// the Account the server knows as its starter, or, for the first
/// invitation, the one that holds the Task's start.
fn may_change_membership(
    transaction: &Transaction<'_>,
    sender: &str,
    task: TaskId,
    invited: bool,
) -> Result<bool, StoreError> {
    let owner: Option<String> = transaction
        .query_row(
            "SELECT owner FROM shared_tasks WHERE task = ?1",
            [task.to_string()],
            |row| row.get(0),
        )
        .optional()?;
    match owner {
        Some(owner) => Ok(owner == sender),
        None if invited => started(transaction, sender, task),
        None => Ok(false),
    }
}

/// Whether `account` holds the `Created` event of `task`.
pub(super) fn started(
    transaction: &Transaction<'_>,
    account: &str,
    task: TaskId,
) -> Result<bool, StoreError> {
    let mut statement =
        transaction.prepare("SELECT payload FROM events WHERE account = ?1 AND task = ?2")?;
    let payloads = statement
        .query_map(params![account, task.to_string()], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(payloads.iter().any(|payload| {
        matches!(decode_event(payload),
            Ok(Some(Event::Task(TaskEvent::Created(created)))) if created.id() == task)
    }))
}

/// Whether `id` is an Account with the address `email`. Check both: a
/// forged address must not invite another Account.
fn is_account(
    transaction: &Transaction<'_>,
    id: AccountId,
    email: &EmailAddress,
) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE id = ?1 AND email = ?2)",
        params![id.to_string(), email.as_str()],
        |row| row.get(0),
    )?)
}

/// Shares `task`, which `owner` started, with `target` from `position`.
/// Inviting a removed Collaborator again moves their Machines' cursors
/// back to the removal, so what they missed while removed reaches them.
fn invite(
    transaction: &Transaction<'_>,
    owner: &str,
    task: TaskId,
    target: AccountId,
    position: i64,
) -> Result<(), StoreError> {
    let (task, target) = (task.to_string(), target.to_string());
    transaction.execute(
        "INSERT OR IGNORE INTO shared_tasks(task, owner, since) VALUES (?1, ?2, ?3)",
        params![task, owner, position],
    )?;
    let removed: Option<i64> = transaction
        .query_row(
            "SELECT removed FROM collaborators WHERE task = ?1 AND account = ?2",
            [&task, &target],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    if let Some(removed) = removed {
        transaction.execute(
            "UPDATE share_cursors SET position = min(position, ?3)
             WHERE task = ?1 AND machine IN (SELECT id FROM machines WHERE account = ?2)",
            params![task, target, removed],
        )?;
    }
    transaction.execute(
        "INSERT INTO collaborators(task, account, invited, removed) VALUES (?1, ?2, ?3, NULL)
         ON CONFLICT(task, account) DO UPDATE SET invited = excluded.invited, removed = NULL",
        params![task, target, position],
    )?;
    Ok(())
}

struct SharedPull {
    events: Vec<SharedEvent>,
    through: Option<u64>,
    more: bool,
}

/// A shared event with the position the server took it in.
type SharedRow = (i64, SharedEvent);

/// The events of other Accounts in the Tasks `account` shares, past
/// `machine`'s cursor in each, in the order the server took them.
fn read_shared(
    connection: &rusqlite::Connection,
    account: &str,
    machine: &str,
    max_events: usize,
    max_bytes: usize,
    allow_oversize: bool,
) -> Result<SharedPull, StoreError> {
    let visible = visible_tasks(connection, account)?;
    if visible.is_empty() {
        return Ok(SharedPull {
            events: Vec::new(),
            through: None,
            more: false,
        });
    }
    // Fetch each Task's prefix in server-position order. The union is sorted
    // before fitting, so no Task can silently leap over an unsent event.
    let mut rows = Vec::new();
    let mut first_unfetched: Option<i64> = None;
    for (task, removed) in visible {
        let prefix = read_task_prefix(
            connection,
            (&task, removed),
            (account, machine),
            (max_events, max_bytes),
        )?;
        rows.extend(prefix.rows);
        if let Some(position) = prefix.unfetched {
            first_unfetched = Some(first_unfetched.map_or(position, |first| first.min(position)));
        }
    }
    rows.sort_by_key(|(position, _)| *position);
    if let Some(first) = first_unfetched {
        rows.retain(|(position, _)| *position < first);
    }
    let (events, last) = take_page(&rows, max_events, max_bytes, allow_oversize);
    let more = first_unfetched.is_some() || events.len() < rows.len();
    let through = if more {
        last
    } else {
        Some(last_position(connection)?)
    };
    Ok(SharedPull {
        events,
        through,
        more,
    })
}

/// The Tasks `account` shares or shared, each with the position it was
/// removed at, if it was.
fn visible_tasks(
    connection: &rusqlite::Connection,
    account: &str,
) -> Result<Vec<(String, Option<i64>)>, StoreError> {
    let mut tasks = connection.prepare(
        "SELECT task, NULL FROM shared_tasks WHERE owner = ?1
         UNION ALL SELECT task, removed FROM collaborators WHERE account = ?1",
    )?;
    Ok(tasks
        .query_map([account], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?)
}

/// The first of one Task's shared events past the asker's cursor.
struct TaskPrefix {
    rows: Vec<SharedRow>,
    /// The first event left out, if the prefix was cut short.
    unfetched: Option<i64>,
}

/// Each event of a shared Task that reaches the other Accounts in it:
/// one from the Account that started it, or from a Collaborator up to
/// their removal. Only the Account that started the Task starts it,
/// invites and removes: a Collaborator's `created`, `collaborator_invited`
/// or `collaborator_removed` would start it over on the others' Machines.
const SHARED_EVENTS: &str = "
    SELECT e.position, e.account, a.email, e.machine, e.sequence, e.hlc, e.task, e.payload
    FROM events e JOIN accounts a ON a.id = e.account
    WHERE e.task = ?1 AND e.account <> ?2 AND e.position > ?3
      AND (?4 IS NULL OR e.position <= ?4)
      AND (e.account = (SELECT owner FROM shared_tasks WHERE task = ?1)
           OR (EXISTS (SELECT 1 FROM collaborators c WHERE c.task = ?1
                  AND c.account = e.account AND (c.removed IS NULL OR e.position <= c.removed))
               AND NOT CASE WHEN json_valid(e.payload)
                   THEN json_extract(e.payload, '$.group') = 'task'
                        AND json_extract(e.payload, '$.kind')
                            IN ('created', 'collaborator_invited', 'collaborator_removed')
                   ELSE 0 END))
    ORDER BY e.position LIMIT ?5";

/// `task`'s events for `asker.1`, a Machine of `asker.0`, past its cursor
/// and up to `removed`: at most `limit.0` events and about `limit.1` bytes.
fn read_task_prefix(
    connection: &rusqlite::Connection,
    (task, removed): (&str, Option<i64>),
    (account, machine): (&str, &str),
    (max_events, max_bytes): (usize, usize),
) -> Result<TaskPrefix, StoreError> {
    let cursor: i64 = connection
        .query_row(
            "SELECT position FROM share_cursors WHERE machine = ?1 AND task = ?2",
            params![machine, task],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0);
    let mut statement = connection.prepare_cached(SHARED_EVENTS)?;
    let limit = i64::try_from(max_events.saturating_add(1)).unwrap_or(i64::MAX);
    let mut found = statement.query(params![task, account, cursor, removed, limit])?;
    let (mut rows, mut bytes) = (Vec::new(), 0);
    while let Some(row) = found.next()? {
        if rows.len() >= max_events || (bytes >= max_bytes && bytes > 0) {
            return Ok(TaskPrefix {
                rows,
                unfetched: Some(row.get(0)?),
            });
        }
        let shared = shared_row(row)?;
        bytes += shared.1.event.payload.len();
        rows.push(shared);
    }
    Ok(TaskPrefix {
        rows,
        unfetched: None,
    })
}

fn shared_row(row: &rusqlite::Row<'_>) -> Result<SharedRow, StoreError> {
    let sender: String = row.get(1)?;
    let email: String = row.get(2)?;
    let writer: String = row.get(3)?;
    let task: String = row.get(6)?;
    Ok((
        row.get(0)?,
        SharedEvent {
            account: parse_id(&sender)?,
            email: parse_email(&email)?,
            event: WireEvent {
                machine: parse_id(&writer)?,
                sequence: u64::try_from(row.get::<_, i64>(4)?).unwrap_or(0),
                hlc: row.get(5)?,
                task: Some(parse_id(&task)?),
                payload: row.get(7)?,
            },
        },
    ))
}

/// The first of `rows` an answer takes: at most `max_events` and about
/// `max_bytes` of payload, and one larger than that alone if
/// `allow_oversize`. With the position of the last one taken.
fn take_page(
    rows: &[SharedRow],
    max_events: usize,
    max_bytes: usize,
    allow_oversize: bool,
) -> (Vec<SharedEvent>, Option<u64>) {
    let (mut events, mut bytes, mut last) = (Vec::new(), 0, None);
    for (position, event) in rows {
        let size = event.event.payload.len();
        if events.len() >= max_events
            || (bytes + size > max_bytes && !(allow_oversize && bytes == 0))
        {
            break;
        }
        bytes += size;
        events.push(event.clone());
        last = Some(u64::try_from(*position).unwrap_or(0));
    }
    (events, last)
}
