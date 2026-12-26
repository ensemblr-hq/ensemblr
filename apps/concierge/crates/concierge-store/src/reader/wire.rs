//! What the Sync server is told an event is about (ADR 0097, 0098).

use concierge_event::codec::{StoredAutomationEvent, StoredEvent, StoredSkillEvent, from_json};
use rusqlite::OptionalExtension as _;
use uuid::Uuid;

use super::Reader;
use crate::error::StoreError;
use crate::keys::{self, Outgoing, PendingEvent, TaskKey};
use crate::projection::key;
use crate::scope::{self, Scope};

impl Reader {
    /// The id the Sync server files the event `payload` under, so it can
    /// remove everything of a moved thing for good without reading any of
    /// it: the id of the event's Task, Project or Automation, a Run's
    /// events under their Automation's, and a Skill's under `skill_scope`
    /// of its name, an id made with a key only the Account has (ADR 0098).
    /// `None` for a tombstone, and for an event of a group or kind this
    /// version can't read.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn wire_scope(
        &self,
        payload: &str,
        skill_scope: &dyn Fn(&str) -> Uuid,
    ) -> Result<Option<Uuid>, StoreError> {
        let Ok(stored) = from_json::<StoredEvent>(payload) else {
            return Ok(None);
        };
        if let StoredEvent::Automation(StoredAutomationEvent::RunStarted { run }) = &stored {
            return Ok(Some(run.automation));
        }
        if let StoredEvent::Skill(skill) = &stored {
            return Ok(skill_name(skill).map(skill_scope));
        }
        let Some(scope) = scope::of(&stored) else {
            return Ok(None);
        };
        match scope {
            Scope::Run(run) => {
                let automation: Option<[u8; 16]> = self
                    .connection
                    .prepare_cached("SELECT automation FROM runs WHERE id = ?1")?
                    .query_row([key(run)], |row| row.get(0))
                    .optional()?;
                Ok(Some(automation.map_or(run, Uuid::from_bytes)))
            }
            other => Ok(Some(other.indexed().1)),
        }
    }

    /// The events of `stream`, one of this Machine's own, above `after`, in
    /// order, at most `max_events` that fit in `max_bytes`, each with the key
    /// it is encrypted with and the Task keys it carries sealed (ADR 0098).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn outgoing_after(
        &self,
        stream: concierge_core::MachineId,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Outgoing>, StoreError> {
        keys::outgoing_after(&self.connection, stream, after, max_events, max_bytes)
    }

    /// The epoch of `task`'s key now: how many removals of a Collaborator
    /// the fold took in it (ADR 0098). 0 for a Task the log holds no start
    /// of.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn task_epoch(&self, task: concierge_core::TaskId) -> Result<u32, StoreError> {
        let epoch: Option<u32> = self
            .connection
            .prepare_cached("SELECT epoch FROM tasks WHERE id = ?1")?
            .query_row([key(task.uuid())], |row| row.get(0))
            .optional()?;
        Ok(epoch.unwrap_or(0))
    }

    /// The keys of `task`, which another Account started, that it sealed to
    /// `account`, the oldest epoch first.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn task_keys(
        &self,
        account: concierge_core::AccountId,
        task: concierge_core::TaskId,
    ) -> Result<Vec<TaskKey>, StoreError> {
        keys::task_keys(&self.connection, account, task)
    }

    /// The public key each of `task`'s Collaborators was invited with, as
    /// the invitation pinned it (ADR 0098), in the order they were invited.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn pinned_keys(
        &self,
        task: concierge_core::TaskId,
    ) -> Result<Vec<(concierge_core::AccountId, Option<String>)>, StoreError> {
        crate::sharing::pinned_keys(&self.connection, task)
    }

    /// The events of `account` a pull brought that this Machine couldn't
    /// decrypt yet, in the order they came.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn pending(
        &self,
        account: concierge_core::AccountId,
    ) -> Result<Vec<PendingEvent>, StoreError> {
        keys::pending(&self.connection, account)
    }

    /// The highest number of each of `account`'s own Machines among the
    /// events waiting for their keys: a pull says it holds them, so the
    /// server sends what follows.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn pending_heads(
        &self,
        account: concierge_core::AccountId,
    ) -> Result<Vec<(concierge_core::MachineId, u64)>, StoreError> {
        keys::pending_heads(&self.connection, account)
    }
}

/// The name of the Skill `event` is about.
pub(crate) fn skill_name(event: &StoredSkillEvent) -> Option<&str> {
    match event {
        StoredSkillEvent::Saved { name, .. }
        | StoredSkillEvent::Enabled { name, .. }
        | StoredSkillEvent::Deleted { name } => Some(name),
        StoredSkillEvent::Unknown => None,
    }
}
