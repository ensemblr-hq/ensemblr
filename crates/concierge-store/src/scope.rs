//! What an event is about, and how a late event rebuilds only that (ADR 0073).
//!
//! Every projection row follows from the events of one thing alone: a Task,
//! a Project, an Automation, a Skill or a Run. A [`Scope`] names that thing. An event
//! that sorts after everything already applied to its scope is folded on top
//! as a local append is. One that sorts before something already applied
//! can't be, so [`rebuild`] empties the scope's rows and folds its events
//! again, in log order.
//!
//! What an event is about comes from its payload alone ([`of`]). The Task
//! the sender says an event belongs to counts for nothing here, and an
//! event this version can't read has no scope: it stays in the log and
//! changes nothing (ADR 0011). `event_scopes` lists each scope's events in
//! the order the log sorts them in. It is filled as events are folded and
//! again whenever the projections rebuild, so a full rebuild and the rebuild
//! of one scope read the same lists.

use rusqlite::{Transaction, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use concierge_event::Hlc;
use concierge_event::codec::{
    StoredActivity, StoredAutomationEvent, StoredEvent, StoredFilesEvent, StoredProjectEvent,
    StoredSkillEvent, StoredTaskEvent,
};

use crate::error::StoreError;
use crate::places::Owner;
use crate::projection::{self, hlc, key, readable};

/// The `kind` `event_scopes` files a Task's events under.
pub(crate) const TASK_KIND: i64 = 3;

/// The Task, Project, Automation, Skill or Run an event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Scope {
    Task(Uuid),
    Project(Uuid),
    Automation(Uuid),
    /// A Skill, by [`skill_id`] of its name.
    Skill(Uuid),
    Run(Uuid),
}

/// Where an event sits in the log: its row on this Machine, and the
/// (clock, Machine, sequence) that orders it on every Machine.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entry {
    pub(crate) position: i64,
    pub(crate) at: Hlc,
    pub(crate) machine: Uuid,
    pub(crate) sequence: i64,
}

impl Scope {
    /// The `kind` and id `event_scopes` files the scope under.
    pub(crate) const fn indexed(self) -> (i64, Uuid) {
        match self {
            Self::Project(id) => (0, id),
            Self::Automation(id) => (1, id),
            Self::Run(id) => (2, id),
            Self::Task(id) => (TASK_KIND, id),
            Self::Skill(id) => (4, id),
        }
    }

    /// The scope `event_scopes` files under `kind` and `id`.
    pub(crate) const fn from_indexed(kind: i64, id: Uuid) -> Option<Self> {
        Some(match kind {
            0 => Self::Project(id),
            1 => Self::Automation(id),
            2 => Self::Run(id),
            TASK_KIND => Self::Task(id),
            4 => Self::Skill(id),
            _ => return None,
        })
    }
}

/// The scope `event` changes the projections of, or `None` for an event of
/// a group or kind this version doesn't know, which changes nothing
/// (ADR 0011).
pub(crate) fn of(event: &StoredEvent) -> Option<Scope> {
    match event {
        StoredEvent::Project(event) => project_of(event).map(Scope::Project),
        StoredEvent::Task(event) => task_of(event).map(Scope::Task),
        StoredEvent::Activity(activity) => activity_of(activity).map(Scope::Task),
        StoredEvent::Automation(event) => automation_of(event),
        StoredEvent::Skill(event) => skill_of(event),
        StoredEvent::Files(event) => files_of(event),
        StoredEvent::Tombstone { .. } | StoredEvent::Unknown => None,
    }
}

fn project_of(event: &StoredProjectEvent) -> Option<Uuid> {
    match event {
        StoredProjectEvent::Created { project } => Some(project.id),
        StoredProjectEvent::Renamed { project, .. }
        | StoredProjectEvent::FolderAttached { project, .. }
        | StoredProjectEvent::FolderModeChanged { project, .. }
        | StoredProjectEvent::FolderDetached { project, .. }
        | StoredProjectEvent::Placed { project, .. }
        | StoredProjectEvent::Deleted { project }
        | StoredProjectEvent::ConnectorsChanged { project, .. }
        | StoredProjectEvent::FolderMapped { project, .. } => Some(*project),
        StoredProjectEvent::Unknown => None,
    }
}

fn task_of(event: &StoredTaskEvent) -> Option<Uuid> {
    match event {
        StoredTaskEvent::Created { task } => Some(task.id),
        StoredTaskEvent::Renamed { task, .. }
        | StoredTaskEvent::Pinned { task, .. }
        | StoredTaskEvent::Unpinned { task }
        | StoredTaskEvent::Placed { task, .. }
        | StoredTaskEvent::Moved { task, .. }
        | StoredTaskEvent::FolderAttached { task, .. }
        | StoredTaskEvent::FolderModeChanged { task, .. }
        | StoredTaskEvent::FolderDetached { task, .. }
        | StoredTaskEvent::FolderMapped { task, .. }
        | StoredTaskEvent::AccessChanged { task, .. }
        | StoredTaskEvent::ApprovalModeChanged { task, .. }
        | StoredTaskEvent::ModelChanged { task, .. }
        | StoredTaskEvent::ThinkingLevelChanged { task, .. }
        | StoredTaskEvent::HarnessChanged { task, .. }
        | StoredTaskEvent::AccountPicked { task, .. }
        | StoredTaskEvent::SessionStarted { task, .. }
        | StoredTaskEvent::ConnectorsChanged { task, .. }
        | StoredTaskEvent::Archived { task }
        | StoredTaskEvent::Unarchived { task }
        | StoredTaskEvent::Deleted { task }
        | StoredTaskEvent::CollaboratorInvited { task, .. }
        | StoredTaskEvent::CollaboratorRemoved { task, .. } => Some(*task),
        StoredTaskEvent::Unknown => None,
    }
}

fn activity_of(activity: &StoredActivity) -> Option<Uuid> {
    match activity {
        StoredActivity::Message { task, .. }
        | StoredActivity::ToolCalled { task, .. }
        | StoredActivity::ToolFinished { task, .. }
        | StoredActivity::OutputRecorded { task, .. }
        | StoredActivity::Notice { task, .. }
        | StoredActivity::CommandOutput { task, .. }
        | StoredActivity::QuestionsAnswered { task, .. }
        | StoredActivity::PermissionAsked { task, .. } => Some(*task),
        StoredActivity::Unknown => None,
    }
}

/// A Run's start is the Run's event, not its Task's, although the log files
/// it under the Task: folding it again would reset how the Run ended.
fn automation_of(event: &StoredAutomationEvent) -> Option<Scope> {
    match event {
        StoredAutomationEvent::Saved { automation } => Some(Scope::Automation(automation.id)),
        StoredAutomationEvent::Deleted { automation }
        | StoredAutomationEvent::Placed { automation, .. }
        | StoredAutomationEvent::ConnectorsChanged { automation, .. } => {
            Some(Scope::Automation(*automation))
        }
        StoredAutomationEvent::RunStarted { run } => Some(Scope::Run(run.id)),
        StoredAutomationEvent::RunEnded { run, .. } => Some(Scope::Run(*run)),
        StoredAutomationEvent::Unknown => None,
    }
}

/// The id a Skill's name files its rows under: a Skill is named, not
/// numbered, and its events scope and its `skills` row share this id.
pub(crate) fn skill_id(name: &str) -> Uuid {
    let digest: [u8; 32] = Sha256::digest(name.as_bytes()).into();
    let (id, _) = digest.split_first_chunk::<16>().unwrap_or((&[0; 16], &[]));
    Uuid::from_bytes(*id)
}

fn skill_of(event: &StoredSkillEvent) -> Option<Scope> {
    match event {
        StoredSkillEvent::Saved { name, .. }
        | StoredSkillEvent::Enabled { name, .. }
        | StoredSkillEvent::Deleted { name } => Some(Scope::Skill(skill_id(name))),
        StoredSkillEvent::Unknown => None,
    }
}

fn files_of(event: &StoredFilesEvent) -> Option<Scope> {
    match event {
        StoredFilesEvent::ScratchStored { task, .. }
        | StoredFilesEvent::SessionStored { task, .. } => Some(Scope::Task(*task)),
        StoredFilesEvent::ProjectFileStored { project, .. } => Some(Scope::Project(*project)),
        StoredFilesEvent::Unknown => None,
    }
}

/// Whether the log already holds an event of `scope` that sorts after
/// `entry`. Such an event was applied before `entry`, so folding `entry` on
/// top of it would reach another result than folding both in log order.
pub(crate) fn is_late(
    transaction: &Transaction<'_>,
    scope: Scope,
    entry: Entry,
) -> Result<bool, StoreError> {
    let (kind, id) = scope.indexed();
    Ok(transaction
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM event_scopes
             WHERE kind = ?1 AND scope = ?2 AND (hlc, machine, sequence) > (?3, ?4, ?5))",
        )?
        .query_row(
            params![
                kind,
                key(id),
                entry.at.to_packed(),
                key(entry.machine),
                entry.sequence
            ],
            |row| row.get(0),
        )?)
}

/// Files the event at `entry` under `scope`.
pub(crate) fn record(
    transaction: &Transaction<'_>,
    scope: Scope,
    entry: Entry,
) -> Result<(), StoreError> {
    let (kind, id) = scope.indexed();
    transaction
        .prepare_cached(
            "INSERT INTO event_scopes (kind, scope, hlc, machine, sequence, position)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![
            kind,
            key(id),
            entry.at.to_packed(),
            key(entry.machine),
            entry.sequence,
            entry.position
        ])?;
    Ok(())
}

/// Empties the rows `scope` has in the projections and folds its events
/// again, in log order.
pub(crate) fn rebuild(transaction: &Transaction<'_>, scope: Scope) -> Result<(), StoreError> {
    clear(transaction, scope)?;
    let (kind, id) = scope.indexed();
    let mut statement = transaction.prepare_cached(
        "SELECT events.position, events.hlc, events.payload, events.machine
         FROM event_scopes JOIN events ON events.position = event_scopes.position
         WHERE event_scopes.scope = ?1 AND event_scopes.kind = ?2
         ORDER BY event_scopes.hlc, event_scopes.machine, event_scopes.sequence",
    )?;
    let mut rows = statement.query(params![key(id), kind])?;
    while let Some(row) = rows.next()? {
        if let Some((event, _)) = readable(&row.get::<_, String>(2)?) {
            projection::apply(
                transaction,
                row.get(0)?,
                hlc(row.get(1)?)?,
                Uuid::from_bytes(row.get(3)?),
                &event,
            )?;
        }
    }
    Ok(())
}

/// Forgets what search finds of the Task `task`: the text of each of its
/// events (ADR 0030).
pub(crate) fn forget_search(
    transaction: &Transaction<'_>,
    task: [u8; 16],
) -> Result<(), StoreError> {
    transaction
        .prepare_cached(
            "DELETE FROM search WHERE rowid IN
             (SELECT position FROM event_scopes WHERE scope = ?1 AND kind = ?2)",
        )?
        .execute(params![task, TASK_KIND])?;
    Ok(())
}

fn scope_id(scope: Scope) -> Uuid {
    match scope {
        Scope::Task(id)
        | Scope::Project(id)
        | Scope::Automation(id)
        | Scope::Skill(id)
        | Scope::Run(id) => id,
    }
}

/// Deletes every projection row that follows from `scope`'s events.
fn clear(transaction: &Transaction<'_>, scope: Scope) -> Result<(), StoreError> {
    let id = key(scope_id(scope));
    let statements: &[&str] = match scope {
        Scope::Task(_) => &[
            "DELETE FROM tasks WHERE id = ?1",
            "DELETE FROM deleted_tasks WHERE id = ?1",
            "DELETE FROM outputs WHERE task = ?1",
            "DELETE FROM scratch_files WHERE task = ?1",
            "DELETE FROM session_parts WHERE task = ?1",
            "DELETE FROM collaborators WHERE task = ?1",
        ],
        Scope::Project(_) => &[
            "DELETE FROM projects WHERE id = ?1",
            "DELETE FROM project_files WHERE project = ?1",
            "DELETE FROM project_blobs WHERE project = ?1",
        ],
        Scope::Automation(_) => &["DELETE FROM automations WHERE id = ?1"],
        Scope::Skill(_) => &["DELETE FROM skills WHERE id = ?1"],
        Scope::Run(_) => &["DELETE FROM runs WHERE id = ?1"],
    };
    for statement in statements {
        transaction
            .prepare_cached(statement)?
            .execute(params![id])?;
    }
    if let Scope::Task(_) = scope {
        forget_search(transaction, id)?;
    }
    crate::homes::clear(transaction, scope)?;
    match scope {
        Scope::Task(task) => crate::places::clear(transaction, Owner::Task(task)),
        Scope::Project(project) => crate::places::clear(transaction, Owner::Project(project)),
        Scope::Automation(_) | Scope::Skill(_) | Scope::Run(_) => Ok(()),
    }
}
