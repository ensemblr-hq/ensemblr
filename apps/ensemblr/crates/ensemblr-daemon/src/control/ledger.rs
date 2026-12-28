//! The guardrails' ledger (Builder B; phase 12's §3.7): a local table
//! (ADR 0113, never synced) of what each tree spent and when. Lifetime
//! counts survive a restart; rate-only rows are pruned after a minute.
//! Count-and-insert runs under one lock, the only writer in the process,
//! and answers a reservation the call settles or refunds.
//!
//! A row is written when the call is reserved, so a reservation counts at
//! once; a refund deletes it. What a tree holds open (terminals, jobs) is
//! the services' to count; the reservations not settled yet are added here,
//! so two calls racing for the last slot can't both take it.

use std::collections::HashMap;
use std::sync::Mutex;

use ensemblr_control::Envelope;
use ensemblr_control::envelope::Code;
use ensemblr_control::guardrails::{Counts, Spend, WINDOW_MS, check};
use ensemblr_core::config::control::ControlConfig;
use ensemblr_policy::Spelling;
use rusqlite::{Connection, Transaction, params};

use crate::shared::Shared;
use crate::state::lock;
use crate::store::{StoreError, local_setting, put_local_setting};

/// The durable high-water mark shared by spends and reset markers.
const LAST_ID: &str = "control_ledger_last_id";

/// The table, as the store's local migration `LOCAL_V9`.
pub(crate) const LOCAL: &str = r"
CREATE TABLE control_ledger (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    key TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;
CREATE INDEX control_ledger_by_key ON control_ledger (kind, key, at);
";

/// The ledger's lock and the slots reserved but not settled, per budget
/// and key.
#[derive(Debug, Default)]
pub(crate) struct Ledger {
    held: Mutex<HashMap<(Spend, String), u32>>,
}

/// One call's spend, until it is settled or refunded.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Reservation {
    spend: Spend,
    key: String,
    row: i64,
}

/// What a reservation is checked against.
#[derive(Clone, Copy)]
pub(crate) struct Ask<'a> {
    /// The budget.
    pub(crate) spend: Spend,
    /// Its key: a tree, or a Session for the Concierge's messages.
    pub(crate) key: &'a str,
    /// The caller's depth.
    pub(crate) depth: u8,
    /// What the services see it hold, counted under the ledger's lock so a
    /// reservation that settles meanwhile is counted once, not missed.
    pub(crate) observed: &'a dyn Fn() -> usize,
    /// How the caller spells the tools.
    pub(crate) spelling: Spelling,
}

/// Reserves one of `ask`'s budget at `now` (milliseconds since the epoch),
/// counted and written under the ledger's lock. What the services hold is
/// observed before the store's lock is taken, because the services take
/// locks of their own.
///
/// # Errors
///
/// The guardrail's `denied-quota` or `denied-rate`; `internal` when the
/// ledger can't be read or written, so nothing is spent unchecked.
pub(crate) fn reserve(
    shared: &Shared,
    ask: Ask<'_>,
    limits: &ControlConfig,
    now: i64,
) -> Result<Reservation, Envelope> {
    let ledger = &shared.control.policy.ledger;
    let mut held = lock(&ledger.held);
    let observed = (ask.observed)();
    let mut store = shared.state.store();
    let (lifetime, last_minute) = store
        .read(|connection| counts(connection, ask.spend, ask.key, now))
        .map_err(|error| failed(&error))?;
    let reserved = held
        .get(&(ask.spend, ask.key.to_owned()))
        .copied()
        .unwrap_or(0);
    let counts = Counts {
        lifetime,
        last_minute,
        held: u32::try_from(observed)
            .unwrap_or(u32::MAX)
            .saturating_add(reserved),
    };
    check(ask.spend, &counts, ask.depth, limits, ask.spelling)?;
    let mut row = 0;
    store
        .local(|sql| {
            row = allocate(sql)?;
            prune(sql, now)?;
            insert(sql, row, ask.spend.kind(), ask.key, now)?;
            Ok(())
        })
        .map_err(|error| failed(&error))?;
    if ask.spend.holds() {
        *held.entry((ask.spend, ask.key.to_owned())).or_default() += 1;
    }
    Ok(Reservation {
        spend: ask.spend,
        key: ask.key.to_owned(),
        row,
    })
}

/// The call that reserved `reservation` happened: its row stays, and the
/// slot it held is the service's to count now.
pub(crate) fn settle(shared: &Shared, reservation: Reservation) {
    let Reservation { spend, key, .. } = reservation;
    release(shared, spend, key);
}

/// The call that reserved `reservation` created nothing: its row goes. The
/// row is matched by its never-reused id, kind and key, so another call's
/// spend and reset markers survive. The held slot is released even when
/// the database refuses the refund.
pub(crate) fn refund(shared: &Shared, reservation: Reservation) {
    let Reservation { spend, key, row } = reservation;
    let deleted = shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM control_ledger WHERE id = ?1 AND kind = ?2 AND key = ?3",
            params![row, spend.kind(), key],
        )
        .map_err(StoreError::from)?;
        Ok(())
    });
    if let Err(error) = deleted {
        tracing::warn!(%error, "couldn't refund a control-layer reservation; it stays spent");
    }
    release(shared, spend, key);
}

/// [`settle`], with `publish` run first under the ledger's lock: what it
/// makes the service count and the reservation it replaces change at once,
/// so no [`reserve`] counts the call twice or not at all. A `publish` that
/// fails settles nothing and hands the reservation back.
pub(crate) fn settle_with<T, E>(
    shared: &Shared,
    reservation: Reservation,
    publish: impl FnOnce() -> Result<T, E>,
) -> Result<T, (E, Reservation)> {
    let mut held = lock(&shared.control.policy.ledger.held);
    match publish() {
        Ok(published) => {
            let Reservation { spend, key, .. } = reservation;
            unhold(&mut held, spend, key);
            Ok(published)
        }
        Err(error) => Err((error, reservation)),
    }
}

/// Starts `spend`'s lifetime budget for `key` over, while the per-minute cap
/// still counts the rows of the last minute: a reset marker row is written,
/// and the lifetime count ignores every row before the latest marker. Rows
/// older than a minute go, as they no longer count for either.
pub(crate) fn reset_lifetime(shared: &Shared, spend: Spend, key: &str) {
    reset_lifetime_at(shared, spend, key, crate::control::dispatch::spend::now());
}

/// [`reset_lifetime`] at `now` (milliseconds since the epoch).
fn reset_lifetime_at(shared: &Shared, spend: Spend, key: &str, now: i64) {
    let marker = reset_kind(spend);
    let cleared = shared.state.store().local(|sql| {
        let row = allocate(sql)?;
        sql.execute(
            "DELETE FROM control_ledger WHERE (kind = ?1 AND at <= ?3 AND key = ?2) \
             OR (kind = ?4 AND key = ?2)",
            params![spend.kind(), key, now - WINDOW_MS, marker],
        )
        .map_err(StoreError::from)?;
        insert(sql, row, &marker, key, now)?;
        Ok(())
    });
    if let Err(error) = cleared {
        tracing::warn!(%error, "couldn't reset a control-layer lifetime budget");
    }
}

/// The `kind` of the marker row [`reset_lifetime`] writes for `spend`.
fn reset_kind(spend: Spend) -> String {
    format!("{}_reset", spend.kind())
}

fn release(shared: &Shared, spend: Spend, key: String) {
    unhold(&mut lock(&shared.control.policy.ledger.held), spend, key);
}

fn unhold(held: &mut HashMap<(Spend, String), u32>, spend: Spend, key: String) {
    if !spend.holds() {
        return;
    }
    let key = (spend, key);
    if let Some(count) = held.get_mut(&key) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            held.remove(&key);
        }
    }
}

/// `spend`'s rows for `key`: all of them, and those of the last minute.
fn counts(
    connection: &Connection,
    spend: Spend,
    key: &str,
    now: i64,
) -> Result<(u32, u32), StoreError> {
    let (lifetime, last_minute): (Option<i64>, Option<i64>) = connection
        .query_row(
            "SELECT SUM(id > (SELECT COALESCE(MAX(id), 0) FROM control_ledger \
                              WHERE kind = ?4 AND key = ?2)), \
                    SUM(at > ?3) \
             FROM control_ledger WHERE kind = ?1 AND key = ?2",
            params![spend.kind(), key, now - WINDOW_MS, reset_kind(spend)],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(StoreError::from)?;
    let count = |value: Option<i64>| u32::try_from(value.unwrap_or(0)).unwrap_or(u32::MAX);
    Ok((count(lifetime), count(last_minute)))
}

/// Allocates a positive id above the table and saved high-water mark in `sql`.
/// Returns the id after saving it in the same transaction as its caller's insert.
///
/// # Errors
/// Returns a store error on malformed settings, exhausted ids, or failed I/O.
fn allocate(sql: &Transaction<'_>) -> Result<i64, StoreError> {
    let saved = local_setting(sql, LAST_ID)?
        .map(|value| {
            value
                .parse::<i64>()
                .map_err(|_| StoreError::Refused("invalid control ledger id"))
        })
        .transpose()?
        .unwrap_or(0);
    let maximum: i64 = sql.query_row(
        "SELECT COALESCE(MAX(id), 0) FROM control_ledger",
        [],
        |row| row.get(0),
    )?;
    let next = maximum
        .max(saved)
        .max(0)
        .checked_add(1)
        .ok_or(StoreError::Refused("control ledger ids exhausted"))?;
    put_local_setting(sql, LAST_ID, Some(&next.to_string()))?;
    Ok(next)
}

/// Writes `kind`, `key` and epoch milliseconds `now` at the allocated `id` in `sql`.
/// Returns success after inserting the row.
///
/// # Errors
///
/// Returns a store error when the insert fails.
fn insert(
    sql: &Transaction<'_>,
    id: i64,
    kind: &str,
    key: &str,
    now: i64,
) -> Result<(), StoreError> {
    sql.execute(
        "INSERT INTO control_ledger (id, kind, key, at) VALUES (?1, ?2, ?3, ?4)",
        params![id, kind, key, now],
    )?;
    Ok(())
}

/// Drops the rate-only rows older than a minute.
fn prune(sql: &Transaction<'_>, now: i64) -> Result<(), StoreError> {
    sql.execute(
        "DELETE FROM control_ledger WHERE kind IN (?1, ?2) AND at <= ?3",
        params![Spend::Terminal.kind(), Spend::Queue.kind(), now - WINDOW_MS],
    )
    .map_err(StoreError::from)?;
    Ok(())
}

fn failed(error: &StoreError) -> Envelope {
    tracing::error!(%error, "the control layer's ledger failed");
    Envelope::new(
        Code::Internal,
        "Ensemblr couldn't read its record of what this delegation tree spent, so it refused the \
         call. Retry once; if it fails again, tell the user.",
    )
}

#[cfg(test)]
mod tests;
