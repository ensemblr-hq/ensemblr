//! Taking in the events other Machines wrote (ADR 0073).

use std::collections::{BTreeSet, HashMap};

use concierge_core::{AccountChoice, AccountId, EmailAddress, MachineId, TaskId};
use concierge_event::{Event, EventId, Hlc, Recorded, Replicated};
use rusqlite::{OptionalExtension as _, Transaction, params};

use concierge_event::codec::StoredEvent;

use super::Store;
use crate::error::StoreError;
use crate::projection::{self, key};
use crate::scope::{self, Entry, Scope};
use crate::sharing;
use crate::streams::{self, Known};

/// What a batch of other Machines' events changed, for the daemon to tell
/// the UIs about as if it had happened here.
///
/// An event this version can't read, such as one from a newer Concierge, is
/// in the log and counted in [`Ingested::added`], and is nowhere else.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one independent flag per kind of thing a batch can change"
)]
pub struct Ingested {
    /// How many events the log didn't hold before and does now, readable or
    /// not.
    pub added: usize,
    /// The new events this version can read, in log order.
    pub recorded: Vec<Recorded>,
    /// The Tasks whose rows were emptied and folded again, because an event
    /// arrived that sorts before one already applied to them. A Task whose
    /// events arrived in order isn't here. Send each of these whole again:
    /// what its subscribers have may no longer be what the log says.
    pub rebuilt_tasks: Vec<TaskId>,
    /// How many things were rebuilt in all, Tasks, Projects, Automations, Skills
    /// and Runs together: 0 when every event went on top of what was there.
    pub rebuilds: usize,
    /// Whether a Project, or one of its files, changed.
    pub projects_changed: bool,
    /// Whether an Automation changed.
    pub automations_changed: bool,
    /// Whether a Run started or ended.
    pub runs_changed: bool,
    /// Whether a Concierge Skill changed.
    pub skills_changed: bool,
    /// How many events were left out because their Machine is one this
    /// Machine's other Accounts already brought, or one of this Machine's
    /// own streams it signed out of with another Account (ADR 0097). A
    /// server that sends them is confused or lying; nothing of them is
    /// stored.
    pub refused: usize,
}

/// An event another Account's Machine wrote in a Task shared with this
/// Account, with that Account (ADR 0086).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SharedEvent {
    /// The event.
    pub event: Replicated,
    /// The Account its Machine is signed in to.
    pub account: AccountId,
    /// That Account's email address.
    pub email: EmailAddress,
}

impl SharedEvent {
    /// `event`, written by a Machine of `account`, whose address is `email`.
    #[must_use]
    pub const fn new(event: Replicated, account: AccountId, email: EmailAddress) -> Self {
        Self {
            event,
            account,
            email,
        }
    }
}

/// Where a batch's events come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// The Account's other Machines: each Machine's events follow on from
    /// the ones held of it.
    Account,
    /// Another Account's Machines, in a Task this Account shares: each
    /// Machine's events have gaps, since it wrote others this Account
    /// doesn't share.
    Shared,
}

/// An event the log didn't hold, which this batch added.
struct Fresh {
    id: EventId,
    at: Hlc,
    event: Option<Event>,
}

/// What the loop over a batch keeps.
#[derive(Default)]
struct Batch {
    /// The highest sequence number held of each Machine the batch names,
    /// counting the batch's own events so far.
    tops: HashMap<MachineId, u64>,
    /// The things an event arrived late for: their rows are folded again
    /// once the whole batch is in.
    late: BTreeSet<Scope>,
    /// Every thing a new event is about, late or not.
    touched: BTreeSet<Scope>,
    fresh: Vec<Fresh>,
    refused: usize,
}

impl Store {
    /// Takes in `events` that other Machines wrote, in one transaction: either
    /// all of them land or none do.
    ///
    /// - An event the log holds already, with the same JSON, is skipped, so a
    ///   batch can be sent again. The events of this Machine's own live
    ///   streams are skipped too.
    /// - An event is stored only when it follows on from the events held of
    ///   its Machine, with no gap, counting the batch's own events before it.
    ///   The log keeps holding each Machine's events as one unbroken run, so
    ///   [`Store::holds`] says all of them in one number.
    /// - The local clock moves past each event's reading, so whatever this
    ///   Machine writes next sorts after it (ADR 0011).
    /// - An event that sorts after every event already applied to the same
    ///   Task, Project, Automation or Run is folded on top. An event that
    ///   sorts before one is a late event, and the batch rebuilds only the
    ///   rows of the things it is late for, once each (ADR 0073). Two
    ///   Machines working on different Tasks never cause a rebuild.
    /// - An event this version can't read is kept, and changes nothing.
    ///
    /// The server decides how far ahead of its clock an event may be stamped
    /// (ADR 0073). This doesn't.
    ///
    /// What this takes in lives on This Machine only, since it doesn't say
    /// which Account it came through: [`Store::ingest_via`] does.
    ///
    /// # Errors
    ///
    /// [`StoreError::ConflictingEvent`] when an event has the id of one the
    /// log holds, with other JSON, and [`StoreError::EventOutOfSequence`]
    /// when one doesn't follow on. [`StoreError::Database`] when SQLite
    /// fails. Nothing of the batch is stored then.
    pub fn ingest(&mut self, events: Vec<Replicated>) -> Result<Ingested, StoreError> {
        let events = events.into_iter().map(|event| (event, None)).collect();
        self.take_in(None, events, Source::Account)
    }

    /// [`Store::ingest`], for `events` that came down from the Sync server of
    /// `account` (ADR 0097). Each event's Machine is recorded as one of
    /// `account`'s, so what it starts lives in `account` and
    /// [`Store::holds_for`] names it. An event of a Machine that came through
    /// another Account, or of a stream this Machine signed out of with
    /// another Account, is left out and counted in [`Ingested::refused`].
    ///
    /// # Errors
    ///
    /// As [`Store::ingest`], and [`StoreError::Unwritable`] when this Machine
    /// has no live stream of `account`.
    pub fn ingest_via(
        &mut self,
        account: AccountId,
        events: Vec<Replicated>,
    ) -> Result<Ingested, StoreError> {
        self.signed_in(account)?;
        let events = events.into_iter().map(|event| (event, None)).collect();
        self.take_in(Some(account), events, Source::Account)
    }

    /// Takes in `events` that other Accounts' Machines wrote in Tasks
    /// shared with this Account (ADR 0086), in one transaction, as
    /// [`Store::ingest`] does with two differences:
    ///
    /// - Each Machine's events come with gaps, since it wrote others this
    ///   Account doesn't share, so none is refused for not following on.
    ///   [`Store::holds`] still names those Machines, but the server keeps
    ///   its own cursors for them.
    /// - Each event's Machine is recorded as its Account's first, so the
    ///   fold tells it from this Account's own and takes only what belongs
    ///   to the Task itself. An event about anything but the Task the server
    ///   passed it for is left out of the log altogether.
    ///
    /// [`Ingested::recorded`] holds only the events the fold took.
    ///
    /// # Errors
    ///
    /// As [`Store::ingest`], without [`StoreError::EventOutOfSequence`].
    pub fn ingest_shared(&mut self, events: Vec<SharedEvent>) -> Result<Ingested, StoreError> {
        self.take_in(None, shared(events), Source::Shared)
    }

    /// [`Store::ingest_shared`], for `events` that came down from the Sync
    /// server of `account`, recorded as [`Store::ingest_via`] records them.
    ///
    /// # Errors
    ///
    /// As [`Store::ingest_shared`] and [`Store::ingest_via`].
    pub fn ingest_shared_via(
        &mut self,
        account: AccountId,
        events: Vec<SharedEvent>,
    ) -> Result<Ingested, StoreError> {
        self.signed_in(account)?;
        self.take_in(Some(account), shared(events), Source::Shared)
    }

    fn signed_in(&self, account: AccountId) -> Result<(), StoreError> {
        let account = AccountChoice::Account(account);
        match self.streams.of(account) {
            Some(_) => Ok(()),
            None => Err(StoreError::Unwritable {
                reason: format!("this Machine isn't signed in to the Account {account}"),
            }),
        }
    }

    fn take_in(
        &mut self,
        via: Option<AccountId>,
        events: Vec<(Replicated, Option<(AccountId, EmailAddress)>)>,
        source: Source,
    ) -> Result<Ingested, StoreError> {
        let now = self.clock.now_millis();
        let mut last = self.last;
        let mut batch = Batch::default();

        let transaction = self.connection.transaction()?;
        for (event, author) in events {
            if !admit(&transaction, via, &event, author.as_ref(), &mut batch)? {
                continue;
            }
            batch.take(&transaction, &event, source, &mut last, now)?;
        }
        for scope in &batch.late {
            scope::rebuild(&transaction, *scope)?;
        }
        let mut streams = self.streams.clone();
        if let Some(via) = via {
            super::moves::follow_moves(&transaction, &mut streams, via, &batch.touched)?;
        }
        transaction.commit()?;

        self.last = last;
        self.streams = streams;
        Ok(batch.finish())
    }
}

/// Whether `event` is taken in at all, noting where its Machine's events
/// came from. A Machine of this Machine's own is skipped, and one that came
/// through another Account than `via` is refused.
fn admit(
    transaction: &Transaction<'_>,
    via: Option<AccountId>,
    event: &Replicated,
    author: Option<&(AccountId, EmailAddress)>,
    batch: &mut Batch,
) -> Result<bool, StoreError> {
    let machine = event.id.machine;
    let came_through = match streams::known(transaction, machine)? {
        Known::Live => return Ok(false),
        Known::Retired(account) => Some(account),
        Known::Source(account) => Some(Some(account)),
        Known::Unknown => None,
    };
    if let (Some(via), Some(account)) = (via, came_through)
        && account != Some(via.uuid())
    {
        batch.refused += 1;
        return Ok(false);
    }
    if let Some(via) = via {
        record_source(transaction, machine, via)?;
    }
    if let Some((account, email)) = author {
        sharing::record_machine(transaction, machine, *account, email)?;
    }
    Ok(true)
}

fn shared(events: Vec<SharedEvent>) -> Vec<(Replicated, Option<(AccountId, EmailAddress)>)> {
    events
        .into_iter()
        .map(|shared| (shared.event, Some((shared.account, shared.email))))
        .collect()
}

/// Records that `machine`'s events came through `account`.
fn record_source(
    transaction: &Transaction<'_>,
    machine: MachineId,
    account: AccountId,
) -> Result<(), StoreError> {
    transaction
        .prepare_cached("INSERT OR IGNORE INTO sources (machine, account) VALUES (?1, ?2)")?
        .execute(params![key(machine.uuid()), key(account.uuid())])?;
    Ok(())
}

impl Batch {
    /// Stores `event`, if the log doesn't hold it, and folds it or marks the
    /// thing it is about for a rebuild.
    fn take(
        &mut self,
        transaction: &Transaction<'_>,
        event: &Replicated,
        source: Source,
        last: &mut Hlc,
        now: u64,
    ) -> Result<(), StoreError> {
        let id = event.id;
        if !self.is_new(transaction, event, source)? {
            return Ok(());
        }

        let readable = projection::readable(&event.payload);
        // Another Account reaches only the Task it shares: an event it says
        // is in one Task and that is about another, or about no Task, isn't
        // taken in.
        if source == Source::Shared
            && let Some((_, decoded)) = &readable
            && (decoded.task().is_none() || decoded.task() != event.task)
        {
            return Ok(());
        }
        // What this version can read says which Task the event is about. The
        // Task the sender gave counts only for an event this version can't
        // read, which changes nothing.
        let task = readable
            .as_ref()
            .map_or(event.task, |(_, event)| event.task());
        let sequence = i64::try_from(id.sequence).map_err(|_| StoreError::SequenceExhausted)?;
        let position = transaction
            .prepare_cached(
                "INSERT INTO events (machine, sequence, hlc, task, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .insert(params![
                key(id.machine.uuid()),
                sequence,
                event.at.to_packed(),
                task.map(|task| key(task.uuid())),
                event.payload
            ])?;
        *last = last.observe(event.at, now);
        self.tops.insert(id.machine, id.sequence);

        let entry = Entry {
            position,
            at: event.at,
            machine: id.machine.uuid(),
            sequence,
        };
        let decoded = match readable {
            Some((stored, decoded)) => {
                // Asked before the fold: a Task's start is taken only while
                // the Task is new here.
                let admitted = sharing::admits(transaction, entry.machine, &stored)?;
                self.fold(transaction, entry, &stored)?;
                admitted.then_some(decoded)
            }
            None => None,
        };
        self.fresh.push(Fresh {
            id,
            at: event.at,
            event: decoded,
        });
        Ok(())
    }

    /// Whether the log lacks `event`: `false` when it holds the very same
    /// event, an error when it holds another under its number, or when one
    /// of the Account's own Machines skips a number.
    fn is_new(
        &mut self,
        transaction: &Transaction<'_>,
        event: &Replicated,
        source: Source,
    ) -> Result<bool, StoreError> {
        let id = event.id;
        let held: Option<String> = transaction
            .prepare_cached("SELECT payload FROM events WHERE machine = ?1 AND sequence = ?2")?
            .query_row(
                params![
                    key(id.machine.uuid()),
                    crate::query::sequence_to_sql(id.sequence)
                ],
                |row| row.get(0),
            )
            .optional()?;
        match held {
            Some(payload) if payload == event.payload => return Ok(false),
            Some(_) => return Err(StoreError::ConflictingEvent { id }),
            None => {}
        }
        if source == Source::Account {
            let expected = self
                .top(transaction, id.machine)?
                .checked_add(1)
                .ok_or(StoreError::SequenceExhausted)?;
            if id.sequence != expected {
                return Err(StoreError::EventOutOfSequence { id, expected });
            }
        }
        Ok(true)
    }

    /// Folds the new event at `entry` on top, or marks its scope for a
    /// rebuild when it sorts before one already applied.
    fn fold(
        &mut self,
        transaction: &Transaction<'_>,
        entry: Entry,
        stored: &StoredEvent,
    ) -> Result<(), StoreError> {
        let Some(scope) = scope::of(stored) else {
            return Ok(());
        };
        let late = self.late.contains(&scope) || scope::is_late(transaction, scope, entry)?;
        scope::record(transaction, scope, entry)?;
        if late {
            self.late.insert(scope);
        } else {
            projection::apply(transaction, entry.position, entry.at, entry.machine, stored)?;
        }
        self.touched.insert(scope);
        Ok(())
    }

    /// The highest sequence number held of `machine`'s events.
    fn top(
        &mut self,
        transaction: &Transaction<'_>,
        machine: MachineId,
    ) -> Result<u64, StoreError> {
        if let Some(top) = self.tops.get(&machine) {
            return Ok(*top);
        }
        let top = crate::replication::last_sequence(transaction, machine)?;
        self.tops.insert(machine, top);
        Ok(top)
    }

    fn finish(self) -> Ingested {
        let mut recorded: Vec<Recorded> = self
            .fresh
            .iter()
            .filter_map(|fresh| {
                fresh.event.clone().map(|event| Recorded {
                    id: fresh.id,
                    at: fresh.at,
                    event,
                })
            })
            .collect();
        recorded.sort_by_key(|recorded| (recorded.at, recorded.id));
        let touched = |wanted: fn(&Scope) -> bool| self.touched.iter().any(wanted);
        Ingested {
            added: self.fresh.len(),
            recorded,
            rebuilds: self.late.len(),
            rebuilt_tasks: self
                .late
                .iter()
                .filter_map(|scope| match scope {
                    Scope::Task(task) => Some(TaskId::from_uuid(*task)),
                    _ => None,
                })
                .collect(),
            projects_changed: touched(|scope| matches!(scope, Scope::Project(_))),
            automations_changed: touched(|scope| matches!(scope, Scope::Automation(_))),
            runs_changed: touched(|scope| matches!(scope, Scope::Run(_))),
            skills_changed: touched(|scope| matches!(scope, Scope::Skill(_))),
            refused: self.refused,
        }
    }
}
