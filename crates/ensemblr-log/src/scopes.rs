//! The late-event rule (ADR 0073): every row an app folds the log into
//! follows from the events of one scope alone, a thing such as a document.
//! An event that sorts after everything already folded into its scope goes
//! on top, as a local append does. One that sorts before something already
//! folded can't, so the scope's rows are emptied and its events folded
//! again, in log order, once per batch.
//!
//! `event_scopes` lists each scope's events in log order. The app says what
//! a payload reads as, which scope it is about and how to fold and clear
//! one, through [`Projection`]; this module keeps the list and decides.

use std::collections::BTreeSet;

use ensemblr_event::Hlc;
use rusqlite::{Row, Transaction, params};
use uuid::Uuid;

use crate::error::{LogError, corrupt};
use crate::table::Entry;

/// The key `event_scopes` files a scope's events under: a small number the
/// app gives each kind of thing it folds, which the log never reads, and
/// the thing's id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeKey {
    /// The app's number for the kind of thing.
    pub kind: i64,
    /// Which one.
    pub id: Uuid,
}

/// What an app folds the log into.
pub trait Projection {
    /// An event as the fold reads it.
    type Event;
    /// The things the fold keeps rows of, each from its own events alone.
    type Scope: Copy + Ord;
    /// What a fold that fails says.
    type Error: From<LogError>;

    /// `payload` as the fold reads it, or `None` for one this version can't
    /// read, which stays in the log and folds into nothing (ADR 0011).
    fn read(&self, payload: &str) -> Option<Self::Event>;

    /// The scope `event` is about, if any.
    fn scope(&self, event: &Self::Event) -> Option<Self::Scope>;

    /// The key `event_scopes` files `scope` under.
    fn key(&self, scope: Self::Scope) -> ScopeKey;

    /// Folds `event`, at `entry`, into the rows.
    ///
    /// # Errors
    ///
    /// Whatever the app's fold fails with.
    fn apply(
        &mut self,
        transaction: &Transaction<'_>,
        entry: Entry,
        event: &Self::Event,
    ) -> Result<(), Self::Error>;

    /// Deletes every row that follows from `scope`'s events.
    ///
    /// # Errors
    ///
    /// Whatever the app's fold fails with.
    fn clear(
        &mut self,
        transaction: &Transaction<'_>,
        scope: Self::Scope,
    ) -> Result<(), Self::Error>;
}

/// Files the event at `entry` under `key`.
///
/// # Errors
///
/// [`LogError::Database`] when SQLite fails.
pub fn record(transaction: &Transaction<'_>, key: ScopeKey, entry: Entry) -> Result<(), LogError> {
    transaction
        .prepare_cached(
            "INSERT INTO event_scopes (kind, scope, hlc, machine, sequence, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![
            key.kind,
            key.id.into_bytes(),
            entry.at.to_packed(),
            entry.machine.into_bytes(),
            entry.sequence,
            entry.position
        ])?;
    Ok(())
}

/// Whether the log already holds an event of `key` that sorts after
/// `entry`. That event was folded before `entry`, so folding `entry` on top
/// of it would reach another result than folding both in log order.
///
/// # Errors
///
/// [`LogError::Database`] when SQLite fails.
pub fn is_late(
    transaction: &Transaction<'_>,
    key: ScopeKey,
    entry: Entry,
) -> Result<bool, LogError> {
    Ok(transaction
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM event_scopes
             WHERE kind = ?1 AND scope = ?2 AND (hlc, machine, sequence) > (?3, ?4, ?5))",
        )?
        .query_row(
            params![
                key.kind,
                key.id.into_bytes(),
                entry.at.to_packed(),
                entry.machine.into_bytes(),
                entry.sequence
            ],
            |row| row.get(0),
        )?)
}

/// Folds one of this Machine's own new events, at `entry`. The clock has
/// seen the whole log, so it sorts after all of it: it is filed and folded
/// on top, never late.
///
/// # Errors
///
/// What [`record`] and the fold fail with.
pub fn fold_local<P: Projection>(
    transaction: &Transaction<'_>,
    projection: &mut P,
    entry: Entry,
    event: &P::Event,
) -> Result<(), P::Error> {
    if let Some(scope) = projection.scope(event) {
        record(transaction, projection.key(scope), entry)?;
    }
    projection.apply(transaction, entry, event)
}

/// Empties `scope`'s rows and folds its events again, in log order.
///
/// # Errors
///
/// [`LogError::Corrupt`] for a row that doesn't read back, and what SQLite
/// and the fold fail with.
pub fn rebuild<P: Projection>(
    transaction: &Transaction<'_>,
    projection: &mut P,
    scope: P::Scope,
) -> Result<(), P::Error> {
    projection.clear(transaction, scope)?;
    let key = projection.key(scope);
    let mut statement = transaction
        .prepare_cached(
            "SELECT events.position, events.hlc, events.machine, events.sequence, events.payload
             FROM event_scopes JOIN events ON events.position = event_scopes.position
             WHERE event_scopes.scope = ?1 AND event_scopes.kind = ?2
             ORDER BY event_scopes.hlc, event_scopes.machine, event_scopes.sequence",
        )
        .map_err(LogError::from)?;
    let mut rows = statement
        .query(params![key.id.into_bytes(), key.kind])
        .map_err(LogError::from)?;
    while let Some(row) = rows.next().map_err(LogError::from)? {
        let (entry, payload) = filed(row)?;
        if let Some(event) = projection.read(&payload) {
            projection.apply(transaction, entry, &event)?;
        }
    }
    Ok(())
}

/// Where the event in a row of [`rebuild`]'s statement sits, and its
/// payload.
fn filed(row: &Row<'_>) -> Result<(Entry, String), LogError> {
    let packed: i64 = row.get(1)?;
    let entry = Entry {
        position: row.get(0)?,
        at: Hlc::from_packed(packed)
            .ok_or_else(|| corrupt(format!("negative clock reading {packed}")))?,
        machine: Uuid::from_bytes(row.get(2)?),
        sequence: row.get(3)?,
    };
    Ok((entry, row.get(4)?))
}

/// The late-event rule for one batch of other Machines' events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebuilds<S> {
    late: BTreeSet<S>,
    touched: BTreeSet<S>,
}

/// What a batch changed: the scopes it rebuilt, because an event arrived
/// late for them, and every scope a new event is about, late or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebuilt<S> {
    /// The scopes whose rows were emptied and folded again.
    pub late: BTreeSet<S>,
    /// Every scope a new event of the batch is about.
    pub touched: BTreeSet<S>,
}

impl<S> Default for Rebuilds<S> {
    fn default() -> Self {
        Self {
            late: BTreeSet::new(),
            touched: BTreeSet::new(),
        }
    }
}

impl<S: Copy + Ord> Rebuilds<S> {
    /// A batch with nothing in it yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Files the new `event`, at `entry`, under its scope, then folds it on
    /// top, or marks the scope for a rebuild when it is late: the batch was
    /// late for the scope already, or the log holds an event of it that
    /// sorts after this one.
    ///
    /// # Errors
    ///
    /// What SQLite and the fold fail with.
    pub fn fold<P: Projection<Scope = S>>(
        &mut self,
        transaction: &Transaction<'_>,
        projection: &mut P,
        entry: Entry,
        event: &P::Event,
    ) -> Result<(), P::Error> {
        let Some(scope) = projection.scope(event) else {
            return Ok(());
        };
        let key = projection.key(scope);
        let late = self.late.contains(&scope) || is_late(transaction, key, entry)?;
        record(transaction, key, entry)?;
        if late {
            self.late.insert(scope);
        } else {
            projection.apply(transaction, entry, event)?;
        }
        self.touched.insert(scope);
        Ok(())
    }

    /// Rebuilds each scope the batch was late for, once, once the whole
    /// batch is in.
    ///
    /// # Errors
    ///
    /// As [`rebuild`].
    pub fn finish<P: Projection<Scope = S>>(
        self,
        transaction: &Transaction<'_>,
        projection: &mut P,
    ) -> Result<Rebuilt<S>, P::Error> {
        for scope in &self.late {
            rebuild(transaction, projection, *scope)?;
        }
        Ok(Rebuilt {
            late: self.late,
            touched: self.touched,
        })
    }
}
