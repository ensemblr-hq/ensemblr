//! Keeping on This Machine only what an Account's server never got, when
//! the Machine leaves the Account without being asked here (ADR 0097).

use concierge_core::{
    AccountChoice, AccountId, AutomationId, MachineId, ProjectId, SkillName, TaskId,
};
use rusqlite::{OptionalExtension as _, Transaction, params};
use uuid::Uuid;

use super::Store;
use super::moves::{Filed, Thing, automation_project};
use super::route;
use crate::error::StoreError;
use crate::projection::key;
use crate::scope::Scope;

/// What [`Store::keep_unsent`] kept on This Machine only, and what it
/// couldn't.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Kept {
    /// Each thing that moved to This Machine only, with everything in it.
    pub moved: Vec<Thing>,
    /// Each thing that couldn't move, such as a shared Task: what the
    /// server never got of it is lost when the Account goes.
    pub lost: Vec<Thing>,
}

impl Store {
    /// Moves each thing of `account` that its stream holds events of past
    /// `held`, which its server never got, to This Machine only (ADR 0097),
    /// so leaving the Account loses nothing written here. A Task or an
    /// Automation in a Project takes its Project along, and a Run its
    /// Automation. The thing isn't recorded as removed from the Account:
    /// its server still has what it got, and a later sign-in brings that
    /// back. Call it before [`Store::forget_account`] when the Machine was
    /// signed out without the user asking here.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails. A thing that can't move
    /// is listed in [`Kept::lost`].
    pub fn keep_unsent(&mut self, account: AccountId, held: u64) -> Result<Kept, StoreError> {
        let choice = AccountChoice::Account(account);
        let Some(stream) = self.streams.of(choice) else {
            return Ok(Kept::default());
        };
        let things = {
            let transaction = self.connection.transaction()?;
            unsent_things(&transaction, stream, held)?
        };
        let mut kept = Kept::default();
        for thing in things {
            if self.home(&thing)? != Some(choice) {
                continue;
            }
            match self.shift(
                &thing,
                AccountChoice::ThisMachineOnly,
                |_| Vec::new(),
                false,
            ) {
                Ok(_) => kept.moved.push(thing),
                Err(StoreError::Unwritable { .. }) => kept.lost.push(thing),
                Err(error) => return Err(error),
            }
        }
        Ok(kept)
    }
}

/// The things `stream` wrote events of past `held`, each as what moves:
/// a Project for what is in one.
fn unsent_things(
    transaction: &Transaction<'_>,
    stream: MachineId,
    held: u64,
) -> Result<Vec<Thing>, StoreError> {
    let mut select = transaction.prepare_cached(
        "SELECT DISTINCT event_scopes.kind, event_scopes.scope FROM events
         JOIN event_scopes ON event_scopes.position = events.position
         WHERE events.machine = ?1 AND events.sequence > ?2",
    )?;
    let held = i64::try_from(held).unwrap_or(i64::MAX);
    let rows = select.query_map(params![key(stream.uuid()), held], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, [u8; 16]>(1)?))
    })?;
    let mut scopes = Vec::new();
    for row in rows {
        let (kind, id) = row?;
        scopes.extend(Scope::from_indexed(kind, Uuid::from_bytes(id)));
    }
    let mut things = Vec::new();
    for scope in scopes {
        if let Some(thing) = what_moves(transaction, scope)?
            && !things.contains(&thing)
        {
            things.push(thing);
        }
    }
    Ok(things)
}

/// The thing that moves to take `scope` along.
fn what_moves(transaction: &Transaction<'_>, scope: Scope) -> Result<Option<Thing>, StoreError> {
    Ok(match scope {
        Scope::Project(project) => Some(Thing::Project(ProjectId::from_uuid(project))),
        Scope::Task(task) => Some(match route::project_of(transaction, task)? {
            Some(project) => Thing::Project(ProjectId::from_uuid(project)),
            None => Thing::Task(TaskId::from_uuid(task)),
        }),
        Scope::Automation(automation) => Some(automation_or_project(transaction, automation)?),
        Scope::Run(run) => {
            let automation: Option<[u8; 16]> = transaction
                .prepare_cached("SELECT automation FROM runs WHERE id = ?1")?
                .query_row(params![key(run)], |row| row.get(0))
                .optional()?;
            match automation {
                Some(automation) => Some(automation_or_project(
                    transaction,
                    Uuid::from_bytes(automation),
                )?),
                None => None,
            }
        }
        Scope::Skill(skill) => {
            let name: Option<String> = transaction
                .prepare_cached("SELECT name FROM skills WHERE id = ?1")?
                .query_row(params![key(skill)], |row| row.get(0))
                .optional()?;
            name.and_then(|name| SkillName::new(name).ok())
                .map(Thing::Skill)
        }
    })
}

fn automation_or_project(
    transaction: &Transaction<'_>,
    automation: Uuid,
) -> Result<Thing, StoreError> {
    Ok(match automation_project(transaction, automation)? {
        Filed::In(project) => Thing::Project(ProjectId::from_uuid(project)),
        Filed::Gone | Filed::Outside => Thing::Automation(AutomationId::from_uuid(automation)),
    })
}
