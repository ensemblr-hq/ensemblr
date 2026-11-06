//! Removing a Project, an Automation or a Skill from an Account for good,
//! as that Account's Sync server did (ADR 0079, 0097).

use std::collections::BTreeSet;

use concierge_core::{AccountChoice, AccountId, MachineId};
use rusqlite::{Transaction, params};
use uuid::Uuid;

use super::Store;
use super::accounts::record_removals;
use super::copy;
use super::moves::Thing;
use super::moves::ids;
use crate::error::StoreError;
use crate::homes;
use crate::projection::key;
use crate::removal::{self, Through};
use crate::scope::Scope;
use crate::streams::Streams;

impl Thing {
    /// The id the Sync server files the thing's events under, as
    /// [`Reader::wire_scope`](crate::Reader::wire_scope) names it for an
    /// event about the thing, with a Skill's under `skill_scope` of its
    /// name: what a server is asked to remove for good when the thing moves
    /// away.
    #[must_use]
    pub fn wire_scope(&self, skill_scope: &dyn Fn(&str) -> Uuid) -> Uuid {
        match self {
            Self::Skill(name) => skill_scope(name.as_str()),
            other => other.scope().indexed().1,
        }
    }
}

impl Store {
    /// Removes the Project, Automation or Skill the Sync server files under
    /// `scope` from `account` for good (ADR 0097), a Skill's scope being
    /// `skill_scope` of its name: the events about it that
    /// the Account's Machines wrote, this Machine's stream of it included,
    /// become tombstones, and it folds again from what is left. An
    /// Automation's Runs go with it. The removal is recorded, so the thing
    /// can't move back into `account`. A copy that moved to another Account
    /// stays.
    ///
    /// A Task goes through [`Store::remove_task_from`]. Doing it again, or to
    /// a thing the log never held, changes nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn remove_scope_from(
        &mut self,
        scope: Uuid,
        account: AccountId,
        skill_scope: &dyn Fn(&str) -> Uuid,
    ) -> Result<(), StoreError> {
        self.remove_scope_reaching(scope, account, skill_scope, None)
    }

    /// [`Store::remove_scope_from`], for a removal the thing came back from
    /// (ADR 0133), as [`Store::remove_task_from_through`] takes a Task.
    ///
    /// # Errors
    ///
    /// As [`Store::remove_scope_from`].
    pub fn remove_scope_from_through(
        &mut self,
        scope: Uuid,
        account: AccountId,
        skill_scope: &dyn Fn(&str) -> Uuid,
        through: &[(MachineId, u64)],
    ) -> Result<(), StoreError> {
        self.remove_scope_reaching(scope, account, skill_scope, Some(through))
    }

    fn remove_scope_reaching(
        &mut self,
        scope: Uuid,
        account: AccountId,
        skill_scope: &dyn Fn(&str) -> Uuid,
        through: Through<'_>,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        // A Skill's scope on the server is made with the Account's key, so
        // the one it stands for here is found by trying each Skill's name.
        let skill = skill_named(&transaction, scope, skill_scope)?;
        let mut scopes = BTreeSet::from([
            Scope::Project(scope),
            Scope::Automation(scope),
            Scope::Skill(skill),
        ]);
        for run in runs_of(&transaction, scope)? {
            scopes.insert(Scope::Run(run));
        }
        let mut streams = self.streams.clone();
        keep_own_writes(&transaction, &mut streams, account, &scopes, through)?;
        let positions = positions_written_by(&transaction, &scopes, account)?;
        let positions = removal::within(&transaction, positions, through)?;
        let originals = copy::originals(&transaction, &positions)?;
        copy::tombstone_all(&transaction, &originals)?;
        copy::rebuild_all(&transaction, &scopes)?;
        if through.is_none() {
            record_removals(
                &transaction,
                account,
                [
                    Scope::Project(scope),
                    Scope::Automation(scope),
                    Scope::Skill(skill),
                ],
            )?;
        }
        crate::keys::drop_pending_of(&transaction, account, scope, through)?;
        transaction.commit()?;
        self.streams = streams;
        Ok(())
    }
}

/// Before what `account`'s Machines wrote of `scopes` goes, copies what
/// this Machine wrote of each in its own stream of `account` into the other
/// place the log holds it, if it holds it elsewhere (ADR 0097). Another
/// Machine moved the thing there, and this one kept writing into
/// `account` until the removal came; without this, that would be lost. An
/// event the other place holds already, with its clock reading and
/// payload, as the mover's copy does, isn't copied again.
pub(super) fn keep_own_writes(
    transaction: &Transaction<'_>,
    streams: &mut Streams,
    account: AccountId,
    scopes: &BTreeSet<Scope>,
    through: Through<'_>,
) -> Result<(), StoreError> {
    let Some(own) = streams.of(AccountChoice::Account(account)) else {
        return Ok(());
    };
    for scope in scopes {
        let Some(elsewhere) = homes::elsewhere(transaction, *scope, account)? else {
            continue;
        };
        let Some(to) = streams.of(elsewhere) else {
            continue;
        };
        let mut mine = Vec::new();
        let written = removal::within(transaction, written_in(transaction, *scope, own)?, through)?;
        for original in copy::originals(transaction, &written)? {
            if original.is_live() && !held_twice(transaction, *scope, &original)? {
                mine.push(original);
            }
        }
        copy::copy_into(transaction, streams, &mine, to, copy::Copy::Kept)?;
    }
    Ok(())
}

/// The positions of the events of `scope` that `stream` wrote.
fn written_in(
    transaction: &Transaction<'_>,
    scope: Scope,
    stream: MachineId,
) -> Result<BTreeSet<i64>, StoreError> {
    let (kind, id) = scope.indexed();
    let mut select = transaction.prepare_cached(
        "SELECT event_scopes.position FROM event_scopes
         JOIN events ON events.position = event_scopes.position
         WHERE event_scopes.kind = ?1 AND event_scopes.scope = ?2 AND events.machine = ?3",
    )?;
    let rows = select.query_map(params![kind, key(id), key(stream.uuid())], |row| {
        row.get::<_, i64>(0)
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Whether the log holds `original` of `scope` a second time, with its
/// clock reading and payload: a copy of it.
fn held_twice(
    transaction: &Transaction<'_>,
    scope: Scope,
    original: &copy::Original,
) -> Result<bool, StoreError> {
    let (kind, id) = scope.indexed();
    Ok(transaction
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM event_scopes
             JOIN events ON events.position = event_scopes.position
             WHERE event_scopes.kind = ?1 AND event_scopes.scope = ?2
               AND events.hlc = ?3 AND events.payload = ?4 AND events.position <> ?5)",
        )?
        .query_row(
            params![
                kind,
                key(id),
                original.at.to_packed(),
                original.payload,
                original.position
            ],
            |row| row.get(0),
        )?)
}

/// The local id of the Skill whose name `skill_scope` turns into `scope`,
/// or `scope` itself when no Skill's name does.
fn skill_named(
    transaction: &Transaction<'_>,
    scope: Uuid,
    skill_scope: &dyn Fn(&str) -> Uuid,
) -> Result<Uuid, StoreError> {
    let mut select = transaction.prepare_cached("SELECT id, name FROM skills")?;
    let rows = select.query_map([], |row| {
        Ok((row.get::<_, [u8; 16]>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (id, name) = row?;
        if skill_scope(&name) == scope {
            return Ok(Uuid::from_bytes(id));
        }
    }
    Ok(scope)
}

/// The Runs of the Automation `automation`, if it is one.
fn runs_of(transaction: &Transaction<'_>, automation: Uuid) -> Result<Vec<Uuid>, StoreError> {
    ids(
        transaction,
        "SELECT id FROM runs WHERE automation = ?1",
        &key(automation),
    )
}

/// The positions of the events of `scopes` that a Machine of `account`
/// wrote: its streams here, live or retired, and the other Machines whose
/// events came through it.
pub(super) fn positions_written_by(
    transaction: &Transaction<'_>,
    scopes: &BTreeSet<Scope>,
    account: AccountId,
) -> Result<BTreeSet<i64>, StoreError> {
    let mut select = transaction.prepare_cached(
        "SELECT event_scopes.position FROM event_scopes
         JOIN events ON events.position = event_scopes.position
         WHERE event_scopes.kind = ?1 AND event_scopes.scope = ?2 AND events.machine IN (
             SELECT machine FROM streams WHERE account = ?3
             UNION SELECT machine FROM sources WHERE account = ?3)",
    )?;
    let mut positions = BTreeSet::new();
    for scope in scopes {
        let (kind, id) = scope.indexed();
        let rows = select.query_map(params![kind, key(id), key(account.uuid())], |row| {
            row.get::<_, i64>(0)
        })?;
        for row in rows {
            positions.insert(row?);
        }
    }
    Ok(positions)
}
