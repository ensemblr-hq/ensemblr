//! The Account's replicated log: events in, events out (ADR 0073).

use std::collections::HashMap;

use concierge_core::{AccountId, MachineId};
use concierge_sync::wire::WireEvent;
use rusqlite::{OptionalExtension as _, Transaction, TransactionBehavior, params};

use super::{Store, StoreError, parse_id};

/// What storing a batch came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stored {
    /// The batch is held, and nothing in it is missing.
    Held {
        /// The highest sequence the server holds for the Machine now.
        held: u64,
        /// How many events were new.
        added: u64,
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
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Pulled, StoreError> {
        let connection = self.lock();
        let account = account.to_string();
        let asker_text = asker.to_string();
        let others = other_machines_with_events(&connection, &account, &asker_text)?;
        let mut rows: Vec<Row> = Vec::new();
        let mut cut_short = false;
        for machine in others {
            let held = holds.get(&machine).copied().unwrap_or(0);
            let run = read_run(
                &connection,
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
        rows.truncate(taken);
        Ok(Pulled {
            events: rows.into_iter().map(|row| row.event).collect(),
            more,
            yours: highest(&connection, &account, &asker_text)?,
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
    for event in events {
        if event.sequence <= held {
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
            let same =
                stored.is_some_and(|stored| stored == (event.hlc, task, event.payload.clone()));
            if !same {
                return Ok(Stored::Conflict {
                    sequence: event.sequence,
                });
            }
        } else if event.sequence == next {
            transaction.execute(
                "INSERT INTO events (account, machine, sequence, hlc, task, payload, received)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    account,
                    machine,
                    i64::try_from(event.sequence).unwrap_or(i64::MAX),
                    event.hlc,
                    event.task.map(|task| task.to_string()),
                    event.payload,
                    now
                ],
            )?;
            next += 1;
            added += 1;
        } else {
            return Ok(Stored::Gap {
                expected: next,
                got: event.sequence,
            });
        }
    }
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
    })
}
