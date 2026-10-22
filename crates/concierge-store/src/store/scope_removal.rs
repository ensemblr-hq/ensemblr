//! Removing a Project, an Automation or a Skill from an Account for good,
//! as that Account's Sync server did (ADR 0079, 0097).

use std::collections::BTreeSet;

use concierge_core::AccountId;
use rusqlite::{Transaction, params};
use uuid::Uuid;

use super::Store;
use super::accounts::record_removals;
use super::copy;
use super::moves::Thing;
use super::moves::ids;
use crate::error::StoreError;
use crate::projection::key;
use crate::scope::Scope;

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
        let positions = positions_written_by(&transaction, &scopes, account)?;
        let originals = copy::originals(&transaction, &positions)?;
        copy::tombstone_all(&transaction, &originals)?;
        copy::rebuild_all(&transaction, &scopes)?;
        record_removals(
            &transaction,
            account,
            [
                Scope::Project(scope),
                Scope::Automation(scope),
                Scope::Skill(skill),
            ],
        )?;
        crate::keys::drop_pending_of(&transaction, account, scope)?;
        transaction.commit()?;
        Ok(())
    }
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
