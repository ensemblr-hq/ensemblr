//! The Account's replicated log: events in, events out (ADR 0073).

use std::collections::{BTreeSet, HashMap, HashSet};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ensemblr_base::{AccountId, MachineId};
use ensemblr_event::BlobHash;
use ensemblr_sync::wire::{App, SealedKeyFor, SharedEvent, WireEvent};
use rusqlite::{OptionalExtension as _, Transaction, TransactionBehavior, params};
use uuid::Uuid;

use super::published::{Freed, drop_unnamed_blobs};
use super::{Store, StoreError, parse_email, parse_id};
use crate::secret::Hash;

/// The columns of `events` an event is read from, after `position`, in the
/// order [`wire_event`] reads them.
const ENVELOPE: &str = "machine, sequence, hlc, task, scope, key, starts_task, invites, removes, sealed, tombstoned, payload";

/// What an event's row costs the Account's limit beyond its key, payload,
/// sealed keys and blobs: its ids, numbers and index entries (ADR 0202).
pub(super) const EVENT_ROW_BYTES: u64 = 512;

/// What each blob an event names costs: its row of `event_blobs` and
/// their index entries (ADR 0202).
pub(super) const EVENT_BLOB_BYTES: u64 = 128;

/// The blobs the event at `?1` names.
const BLOBS_OF: &str = "SELECT hash FROM event_blobs WHERE position = ?1 ORDER BY hash";

/// How many bytes of payload `event` holds once decoded, which is what the
/// server's limits count. A payload that isn't base64 counts as its text.
pub(crate) fn payload_bytes(event: &WireEvent) -> usize {
    let text = event.payload.as_bytes();
    let padding = text
        .iter()
        .rev()
        .take(2)
        .take_while(|b| **b == b'=')
        .count();
    (text.len() / 4 * 3).saturating_sub(padding)
}

/// What `event` adds to a pull's answer: its payload, its key, its sealed
/// keys and each blob it names (an over-estimate of one hash in JSON), so a
/// page of events with big envelopes still fits the client's limit.
pub(crate) fn pulled_bytes(event: &WireEvent) -> usize {
    let sealed = event
        .sealed
        .iter()
        .fold(0usize, |sum, sealed| sum.saturating_add(sealed.key.len()));
    let blobs = event
        .blobs
        .len()
        .saturating_mul(usize::try_from(EVENT_BLOB_BYTES).unwrap_or(usize::MAX));
    payload_bytes(event)
        .saturating_add(event.key.len())
        .saturating_add(sealed)
        .saturating_add(blobs)
}

/// Whether `payload` is base64 the server can count: standard, padded and
/// canonical, so the text is the same however a Machine sends it again.
pub(crate) fn is_payload(payload: &str) -> bool {
    STANDARD.decode(payload).is_ok()
}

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
        tasks: Vec<Uuid>,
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
    /// Holding the batch would take the Account over its limit. Nothing of
    /// it is held.
    Full {
        /// How many bytes the Account holds.
        used: u64,
    },
    /// The Machine signed out after its batch was accepted. Nothing of it
    /// is held.
    SignedOut,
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
    /// what the server holds of that Machine and keep the Account within
    /// `limit` bytes. All or nothing. `app` is the Machine's: its stream and
    /// the Tasks it shares are that app's. A batch whose token, `token_hash`,
    /// no Machine holds any more is refused, even if its Machine signed in
    /// again since.
    pub(crate) fn store_events(
        &self,
        (account, machine, app): (AccountId, MachineId, App),
        token_hash: &Hash,
        events: &[WireEvent],
        (now, limit): (i64, u64),
    ) -> Result<Stored, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !token_held(&transaction, token_hash)? {
            return Ok(Stored::SignedOut);
        }
        let stored = append(&transaction, (account, machine, app), events, (now, limit))?;
        // Anything but a held batch rolls back as the transaction drops.
        if matches!(stored, Stored::Held { .. }) {
            transaction.commit()?;
        }
        Ok(stored)
    }

    /// The events of the Account's other Machines of `app`, the asker's,
    /// past what `holds` says the asking Machine has, in the order the
    /// server took them: at most `max_events`, and about `max_bytes` of
    /// payload and envelope, though never fewer than one event. `None` when
    /// no Machine holds the asker's token, `token_hash`, any more: a pull
    /// that outlived its sign-out mustn't bring back its cursors.
    pub(crate) fn pull_events(
        &self,
        (account, asker, app): (AccountId, MachineId, App),
        token_hash: &Hash,
        holds: &HashMap<MachineId, u64>,
        shared_applied: Option<u64>,
        (max_events, max_bytes): (usize, usize),
    ) -> Result<Option<Pulled>, StoreError> {
        let mut connection = self.lock();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !token_held(&transaction, token_hash)? {
            return Ok(None);
        }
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
        let others = other_machines_with_events(&transaction, &account, &asker_text, app)?;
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
            .map(|row| pulled_bytes(&row.event))
            .sum();
        rows.truncate(taken);
        let shared = read_shared(
            &transaction,
            (&account, app),
            &asker_text,
            max_events.saturating_sub(taken),
            max_bytes.saturating_sub(own_bytes),
            taken == 0,
        )?;
        let more = more || shared.more;
        let yours = highest(&transaction, &account, &asker_text)?;
        transaction.commit()?;
        Ok(Some(Pulled {
            events: rows.into_iter().map(|row| row.event).collect(),
            more,
            yours,
            shared: shared.events,
            shared_through: shared.through,
        }))
    }
}

/// Whether a Machine still holds the token `token_hash`, as `connection`
/// sees it.
///
/// # Errors
///
/// When the database can't be read.
pub(super) fn token_held(
    connection: &rusqlite::Connection,
    token_hash: &Hash,
) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM machines WHERE token_hash = ?1)",
        [token_hash.as_slice()],
        |row| row.get(0),
    )
}

/// One Machine's events past what the asker holds of them.
struct Run {
    rows: Vec<Row>,
    /// Whether the Machine has more than `rows`.
    cut_short: bool,
}

/// The first of `machine`'s events past `held`, as many as could fit in
/// an answer on their own: at most `limit.0` events and about `limit.1`
/// bytes of payload and envelope.
fn read_run(
    connection: &rusqlite::Connection,
    account: &str,
    machine: MachineId,
    held: u64,
    limit: (usize, usize),
) -> Result<Run, StoreError> {
    let (max_events, max_bytes) = limit;
    let mut statement = connection.prepare_cached(&format!(
        "SELECT position, {ENVELOPE} FROM events
         WHERE account = ?1 AND machine = ?2 AND sequence > ?3
         ORDER BY sequence LIMIT ?4"
    ))?;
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
        let position: i64 = row.get(0)?;
        let mut event = wire_event(row, 1)?;
        event.blobs = blobs_of(connection, position)?;
        bytes += pulled_bytes(&event);
        rows.push(Row { position, event });
    }
    Ok(Run {
        rows,
        cut_short: false,
    })
}

/// How many of `rows`, in order, an answer takes: at most `max_events`
/// and about `max_bytes` of payload and envelope, but at least one.
fn fit(rows: &[Row], max_events: usize, max_bytes: usize) -> usize {
    let (mut taken, mut bytes) = (0, 0);
    for row in rows {
        let size = pulled_bytes(&row.event);
        if taken >= max_events || (taken > 0 && bytes + size > max_bytes) {
            break;
        }
        bytes += size;
        taken += 1;
    }
    taken
}

/// The Machines of `app` other than `asker` that have events in the
/// Account.
fn other_machines_with_events(
    connection: &rusqlite::Connection,
    account: &str,
    asker: &str,
    app: App,
) -> Result<Vec<MachineId>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT machine FROM event_heads WHERE account = ?1 AND machine <> ?2 AND app = ?3",
    )?;
    let machines = statement
        .query_map([account, asker, app.as_str()], |row| {
            row.get::<_, String>(0)
        })?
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

/// What a batch's new events touched beyond the log.
#[derive(Default)]
struct Touched {
    /// Shared Tasks they belong to.
    tasks: HashSet<Uuid>,
    /// Accounts whose membership they changed.
    changed: HashSet<AccountId>,
    /// Blobs the events stored as tombstones named. They go once the whole
    /// batch is in, for a later event of it may name them too.
    candidates: BTreeSet<String>,
}

/// Reads an event from `row`, whose envelope starts at column `at` in the
/// order of [`ENVELOPE`]. Its blobs are left for the caller to fill in.
pub(super) fn wire_event(row: &rusqlite::Row<'_>, at: usize) -> Result<WireEvent, StoreError> {
    let sealed = row
        .get::<_, Option<String>>(at + 9)?
        .map(|sealed| serde_json::from_str::<Vec<SealedKeyFor>>(&sealed))
        .transpose()
        .map_err(|error| StoreError::Corrupt(format!("sealed keys: {error}")))?;
    Ok(WireEvent {
        machine: parse_id(&row.get::<_, String>(at)?)?,
        sequence: u64::try_from(row.get::<_, i64>(at + 1)?).unwrap_or(0),
        hlc: row.get(at + 2)?,
        task: optional_id(row, at + 3)?,
        scope: optional_id(row, at + 4)?,
        key: row.get(at + 5)?,
        starts_task: row.get(at + 6)?,
        invites: optional_id(row, at + 7)?,
        removes: optional_id(row, at + 8)?,
        sealed: sealed.unwrap_or_default(),
        blobs: Vec::new(),
        tombstone: row.get(at + 10)?,
        moved_in: false,
        payload: row.get(at + 11)?,
    })
}

/// The id in column `column` of `row`, if it holds one.
fn optional_id<T: std::str::FromStr>(
    row: &rusqlite::Row<'_>,
    column: usize,
) -> Result<Option<T>, StoreError> {
    row.get::<_, Option<String>>(column)?
        .as_deref()
        .map(parse_id)
        .transpose()
}

/// The blobs the event at `position` names, in the order of their hashes.
pub(super) fn blobs_of(
    connection: &rusqlite::Connection,
    position: i64,
) -> Result<Vec<BlobHash>, StoreError> {
    let mut statement = connection.prepare_cached(BLOBS_OF)?;
    let hashes = statement
        .query_map([position], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    hashes.iter().map(|hash| parse_id(hash)).collect()
}

/// The hashes of `blobs`, sorted and without repeats: how the server keeps
/// them.
fn blob_hashes(blobs: &[BlobHash]) -> BTreeSet<String> {
    blobs.iter().map(ToString::to_string).collect()
}

/// Whether `event`, which the server holds a sequence number of already, is
/// what it holds there: the same envelope and payload, or the tombstone the
/// event was rewritten to, with the same clock reading and Task (ADR 0095).
fn is_same_as_held(
    transaction: &Transaction<'_>,
    (account, machine): (&str, &str),
    event: &WireEvent,
) -> Result<bool, StoreError> {
    let sequence = i64::try_from(event.sequence).unwrap_or(i64::MAX);
    let mut statement = transaction.prepare_cached(&format!(
        "SELECT position, {ENVELOPE} FROM events
         WHERE account = ?1 AND machine = ?2 AND sequence = ?3"
    ))?;
    let mut rows = statement.query(params![account, machine, sequence])?;
    let Some(row) = rows.next()? else {
        return Ok(false);
    };
    let position: i64 = row.get(0)?;
    let mut stored = wire_event(row, 1)?;
    if stored.tombstone && stored.hlc == event.hlc && stored.task == event.task {
        return Ok(true);
    }
    stored.blobs = blobs_of(transaction, position)?;
    let sent = WireEvent {
        blobs: blob_hashes(&event.blobs)
            .iter()
            .map(|hash| parse_id(hash))
            .collect::<Result<_, _>>()?,
        // The stored row has no `moved_in` column: it always reads false.
        moved_in: false,
        ..event.clone()
    };
    Ok(stored == sent)
}

/// Whether the server removed what `event` is about from `account` for good:
/// its Task, or its scope as a Task's id, was removed from `account`, or its
/// scope was.
fn is_removed_event(
    transaction: &Transaction<'_>,
    account: &str,
    event: &WireEvent,
) -> Result<bool, StoreError> {
    // A scope that is a Task's id counts as the Task, so a removed Task
    // can't be named around.
    let tasks = [event.task, event.scope];
    for task in tasks.into_iter().flatten() {
        if is_removed(transaction, account, task)? {
            return Ok(true);
        }
    }
    let Some(scope) = event.scope else {
        return Ok(false);
    };
    Ok(transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM removed_scopes WHERE account = ?1 AND scope = ?2)",
        params![account, scope.to_string()],
        |row| row.get(0),
    )?)
}

/// Stores `event`, the next of the Machine's, and answers what its row is
/// charged against the Account's limit (ADR 0202). What was removed from
/// the server for good gets a tombstone in the payload's place, so nothing
/// of it comes back and the Machine's numbers stay unbroken.
fn insert_event(
    transaction: &Transaction<'_>,
    (account, machine, app): (&str, &str, App),
    event: &WireEvent,
    now: i64,
    touched: &mut Touched,
) -> Result<u64, StoreError> {
    let position = next_position(transaction)?;
    if event.moved_in && !event.tombstone {
        super::removal::take_back(transaction, account, event)?;
    }
    let tombstoned = event.tombstone || is_removed_event(transaction, account, event)?;
    let sealed = (!tombstoned && !event.sealed.is_empty())
        .then(|| serde_json::to_string(&event.sealed))
        .transpose()
        .map_err(|error| StoreError::Corrupt(format!("sealed keys: {error}")))?;
    transaction.execute(
        "INSERT INTO events (position, account, machine, sequence, hlc, task, scope, key,
                             starts_task, invites, removes, sealed, tombstoned, payload, received)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            position,
            account,
            machine,
            i64::try_from(event.sequence).unwrap_or(i64::MAX),
            event.hlc,
            event.task.map(|task| task.to_string()),
            event.scope.map(|scope| scope.to_string()),
            event.key,
            event.starts_task,
            event
                .invites
                .filter(|_| !tombstoned)
                .map(|id| id.to_string()),
            event
                .removes
                .filter(|_| !tombstoned)
                .map(|id| id.to_string()),
            sealed,
            tombstoned,
            if tombstoned {
                ""
            } else {
                event.payload.as_str()
            },
            now
        ],
    )?;
    let row = EVENT_ROW_BYTES.saturating_add(byte_count(&event.key));
    if tombstoned {
        // The bytes of a file the tombstone replaces must not outlive it.
        touched.candidates.extend(blob_hashes(&event.blobs));
        return Ok(row);
    }
    let blobs = blob_hashes(&event.blobs);
    let named = EVENT_BLOB_BYTES.saturating_mul(u64::try_from(blobs.len()).unwrap_or(u64::MAX));
    for hash in blobs {
        transaction.execute(
            "INSERT INTO event_blobs (account, position, hash) VALUES (?1, ?2, ?3)",
            params![account, position, hash],
        )?;
    }
    if let Some(task) = event.task {
        apply_membership(
            transaction,
            (account, app),
            task,
            event,
            position,
            &mut touched.changed,
        )?;
        if is_shared(transaction, task)? {
            touched.tasks.insert(task);
        }
    }
    Ok(row
        .saturating_add(byte_count(&event.payload))
        .saturating_add(sealed.as_deref().map_or(0, byte_count))
        .saturating_add(named))
}

fn byte_count(text: &str) -> u64 {
    u64::try_from(text.len()).unwrap_or(u64::MAX)
}

fn append(
    transaction: &Transaction<'_>,
    (account, machine, app): (AccountId, MachineId, App),
    events: &[WireEvent],
    (now, limit): (i64, u64),
) -> Result<Stored, StoreError> {
    let (account, machine) = (account.to_string(), machine.to_string());
    let held = highest(transaction, &account, &machine)?;
    let mut next = held + 1;
    let mut added = 0;
    let mut bytes: u64 = 0;
    let mut touched = Touched::default();
    for event in events {
        if event.sequence <= held {
            if !is_same_as_held(transaction, (&account, &machine), event)? {
                return Ok(Stored::Conflict {
                    sequence: event.sequence,
                });
            }
        } else if event.sequence == next {
            let stored = insert_event(
                transaction,
                (&account, &machine, app),
                event,
                now,
                &mut touched,
            )?;
            bytes = bytes.saturating_add(stored);
            next += 1;
            added += 1;
        } else {
            return Ok(Stored::Gap {
                expected: next,
                got: event.sequence,
            });
        }
    }
    if bytes > 0 {
        let used = super::blobs::usage(transaction, &account)?;
        if used.saturating_add(bytes) > limit {
            return Ok(Stored::Full { used });
        }
    }
    let freed = drop_unnamed_blobs(transaction, &account, touched.candidates)?;
    if added > 0 {
        // A stream is its first Machine's app's for good.
        transaction.execute(
            "INSERT INTO event_heads (account, machine, sequence, app, bytes)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (account, machine)
             DO UPDATE SET sequence = excluded.sequence, bytes = bytes + excluded.bytes",
            params![
                account,
                machine,
                i64::try_from(next - 1).unwrap_or(i64::MAX),
                app.as_str(),
                i64::try_from(bytes).unwrap_or(i64::MAX)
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

/// Whether `task` was removed from `account` for good: by it, or by the
/// Account that started it while it shared the Task, as `connection` sees it.
///
/// # Errors
///
/// [`StoreError`] when the database can't be read.
pub(super) fn is_removed(
    connection: &rusqlite::Connection,
    account: &str,
    task: Uuid,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM removed_tasks WHERE task = ?1 AND account = ?2)",
        params![task.to_string(), account],
        |row| row.get(0),
    )?)
}

fn is_shared(connection: &rusqlite::Connection, task: Uuid) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM shared_tasks WHERE task = ?1)",
        [task.to_string()],
        |row| row.get(0),
    )?)
}

/// Applies the membership change `event` makes in `task`, if it makes one:
/// it names the Account it invites or removes in its envelope. An invalid
/// or inapplicable one remains in the log.
fn apply_membership(
    transaction: &Transaction<'_>,
    (sender, app): (&str, App),
    task: Uuid,
    event: &WireEvent,
    position: i64,
    changed: &mut HashSet<AccountId>,
) -> Result<(), StoreError> {
    let (invited, target) = match (event.invites, event.removes) {
        (Some(target), _) => (true, target),
        (None, Some(target)) => (false, target),
        (None, None) => return Ok(()),
    };
    if target.to_string() == sender
        || !may_change_membership(transaction, sender, task, invited)?
        || !is_account(transaction, target)?
    {
        return Ok(());
    }
    let applied = if invited {
        invite(transaction, (sender, app), task, target, position)?
    } else {
        transaction.execute(
            "UPDATE collaborators SET removed = ?3 WHERE task = ?1 AND account = ?2 AND removed IS NULL",
            params![task.to_string(), target.to_string(), position],
        )? > 0
    };
    if applied {
        changed.insert(target);
    }
    Ok(())
}

/// Whether `sender` may invite (`invited`) or remove someone in `task`:
/// the Account the server knows as its starter, or, for the first
/// invitation, the one that holds the Task's start.
fn may_change_membership(
    transaction: &Transaction<'_>,
    sender: &str,
    task: Uuid,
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

/// Whether `account` holds the event that starts `task`, which its envelope
/// says it is, and was the first Account to push any event of the Task: a
/// later Account can't take the Task's id over by claiming a start.
pub(super) fn started(
    transaction: &Transaction<'_>,
    account: &str,
    task: Uuid,
) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM events
         WHERE account = ?1 AND task = ?2 AND starts_task = 1 AND tombstoned = 0)
         AND ?1 = (SELECT account FROM events WHERE task = ?2 ORDER BY position LIMIT 1)",
        params![account, task.to_string()],
        |row| row.get(0),
    )?)
}

/// Whether `id` is an Account on this server.
fn is_account(transaction: &Transaction<'_>, id: AccountId) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE id = ?1)",
        params![id.to_string()],
        |row| row.get(0),
    )?)
}

/// Shares `task`, which `owner` started on a Machine of `app`, with
/// `target` from `position`. Inviting a removed Collaborator again moves
/// their Machines' cursors back to the removal, so what they missed while
/// removed reaches them.
fn invite(
    transaction: &Transaction<'_>,
    (owner, app): (&str, App),
    task: Uuid,
    target: AccountId,
    position: i64,
) -> Result<bool, StoreError> {
    let (task, target) = (task.to_string(), target.to_string());
    transaction.execute(
        "INSERT OR IGNORE INTO shared_tasks(task, owner, since, app) VALUES (?1, ?2, ?3, ?4)",
        params![task, owner, position, app.as_str()],
    )?;
    // Another Account that already shares the Task owns it: no invitation of
    // anyone else's makes a share of its own.
    let held_by: String = transaction.query_row(
        "SELECT owner FROM shared_tasks WHERE task = ?1",
        [&task],
        |row| row.get(0),
    )?;
    if held_by != owner {
        return Ok(false);
    }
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
    Ok(true)
}

struct SharedPull {
    events: Vec<SharedEvent>,
    through: Option<u64>,
    more: bool,
}

/// The events of other Accounts in the Tasks of `app` that `account`
/// shares, past `machine`'s cursor in each, in the order the server took
/// them.
fn read_shared(
    connection: &rusqlite::Connection,
    (account, app): (&str, App),
    machine: &str,
    max_events: usize,
    max_bytes: usize,
    allow_oversize: bool,
) -> Result<SharedPull, StoreError> {
    let visible = visible_tasks(connection, account, app)?;
    if visible.is_empty() {
        return Ok(SharedPull {
            events: Vec::new(),
            through: None,
            more: false,
        });
    }
    // The first `max_events + 1` positions of all the Tasks lie among each
    // Task's first `max_events + 1`. Only positions are read for each; the
    // events are read whole in server-position order until the answer is
    // full, so no Task can leap over an unsent event.
    let mut positions = Vec::new();
    for (task, removed) in visible {
        positions.extend(task_positions(
            connection,
            (&task, removed),
            (account, machine),
            max_events,
        )?);
    }
    positions.sort_unstable();
    positions.truncate(max_events.saturating_add(1));
    let (events, last, more) = take_page(
        connection,
        &positions,
        (max_events, max_bytes),
        allow_oversize,
    )?;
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

/// The Tasks of `app` that `account` shares or shared, each with the
/// position it was removed at, if it was.
fn visible_tasks(
    connection: &rusqlite::Connection,
    account: &str,
    app: App,
) -> Result<Vec<(String, Option<i64>)>, StoreError> {
    let mut tasks = connection.prepare(
        "SELECT task, NULL FROM shared_tasks WHERE owner = ?1 AND app = ?2
         UNION ALL SELECT c.task, c.removed FROM collaborators c
             JOIN shared_tasks s ON s.task = c.task
             WHERE c.account = ?1 AND s.app = ?2",
    )?;
    Ok(tasks
        .query_map([account, app.as_str()], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?)
}

/// The position of each event of a shared Task that reaches the other
/// Accounts in it: one from the Account that started it, or from a
/// Collaborator up to their removal. Only the Account that started the
/// Task starts it, invites and removes: a Collaborator's event that starts
/// the Task or names an Account to invite or remove would start it over on
/// the others' Machines. The envelope says which those are.
const SHARED_POSITIONS: &str = "
    SELECT e.position
    FROM events e JOIN accounts a ON a.id = e.account
    WHERE e.task = ?1 AND e.account <> ?2 AND e.position > ?3
      AND (?4 IS NULL OR e.position <= ?4)
      AND (e.account = (SELECT owner FROM shared_tasks WHERE task = ?1)
           OR (EXISTS (SELECT 1 FROM collaborators c WHERE c.task = ?1
                  AND c.account = e.account AND (c.removed IS NULL OR e.position <= c.removed))
               AND e.starts_task = 0 AND e.invites IS NULL AND e.removes IS NULL))
    ORDER BY e.position LIMIT ?5";

/// The positions of `task`'s events for `asker.1`, a Machine of
/// `asker.0`, past its cursor and up to `removed`: the first
/// `max_events + 1` of them.
fn task_positions(
    connection: &rusqlite::Connection,
    (task, removed): (&str, Option<i64>),
    (account, machine): (&str, &str),
    max_events: usize,
) -> Result<Vec<i64>, StoreError> {
    let cursor: i64 = connection
        .query_row(
            "SELECT position FROM share_cursors WHERE machine = ?1 AND task = ?2",
            params![machine, task],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0);
    let mut statement = connection.prepare_cached(SHARED_POSITIONS)?;
    let limit = i64::try_from(max_events.saturating_add(1)).unwrap_or(i64::MAX);
    let positions = statement
        .query_map(params![task, account, cursor, removed, limit], |row| {
            row.get(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(positions)
}

/// The shared event at `position`, with the Account that sent it.
fn shared_event_at(
    connection: &rusqlite::Connection,
    position: i64,
) -> Result<SharedEvent, StoreError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT e.account, a.email, {ENVELOPE} FROM events e JOIN accounts a ON a.id = e.account
         WHERE e.position = ?1"
    ))?;
    let mut rows = statement.query([position])?;
    let row = rows
        .next()?
        .ok_or_else(|| StoreError::Corrupt(format!("no event at position {position}")))?;
    let sender: String = row.get(0)?;
    let email: String = row.get(1)?;
    let mut event = wire_event(row, 2)?;
    event.blobs = blobs_of(connection, position)?;
    Ok(SharedEvent {
        account: parse_id(&sender)?,
        email: parse_email(&email)?,
        event,
    })
}

/// The events at the first of `positions`, which are in order, that an
/// answer takes: at most `limit.0` and about `limit.1` bytes of payload and envelope,
/// and one larger than that alone if `allow_oversize`. Each is read only
/// once it is the next to take. With the position of the last one taken,
/// and whether any of `positions` was left out.
fn take_page(
    connection: &rusqlite::Connection,
    positions: &[i64],
    (max_events, max_bytes): (usize, usize),
    allow_oversize: bool,
) -> Result<(Vec<SharedEvent>, Option<u64>, bool), StoreError> {
    let (mut events, mut bytes, mut last) = (Vec::new(), 0, None);
    for &position in positions {
        if events.len() >= max_events {
            return Ok((events, last, true));
        }
        let event = shared_event_at(connection, position)?;
        let size = pulled_bytes(&event.event);
        if bytes + size > max_bytes && !(allow_oversize && bytes == 0) {
            return Ok((events, last, true));
        }
        bytes += size;
        events.push(event);
        last = Some(u64::try_from(position).unwrap_or(0));
    }
    Ok((events, last, false))
}

#[cfg(test)]
mod tests;
