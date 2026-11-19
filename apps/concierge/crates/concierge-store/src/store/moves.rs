//! Moving a thing to another Account, or to This Machine only (ADR 0097).

use std::collections::BTreeSet;

use concierge_core::{
    AccountChoice, AccountId, AutomationId, MachineId, ProjectId, SkillName, TaskId,
};
use concierge_event::codec::{StoredEvent, StoredProjectEvent, StoredTaskEvent};
use concierge_event::{Recorded, TaskEvent};
use rusqlite::{OptionalExtension as _, Transaction, params};
use uuid::Uuid;

use super::Store;
use super::accounts::{record_removals, was_removed};
use super::copy::{self, Copy, Original};
use super::route::{self, not_signed_in};
use crate::error::StoreError;
use crate::homes;
use crate::projection::{key, readable};
use crate::scope::{Scope, skill_id};
use crate::streams::{self, Known, Streams};

/// A thing that lives in one Account, or on This Machine only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thing {
    /// A Task.
    Task(TaskId),
    /// A Project, with its Tasks, Automations, Runs and files.
    Project(ProjectId),
    /// An Automation, with its Runs and their Tasks.
    Automation(AutomationId),
    /// A Concierge Skill.
    Skill(SkillName),
}

impl Thing {
    pub(crate) fn scope(&self) -> Scope {
        match self {
            Self::Task(task) => Scope::Task(task.uuid()),
            Self::Project(project) => Scope::Project(project.uuid()),
            Self::Automation(automation) => Scope::Automation(automation.uuid()),
            Self::Skill(name) => Scope::Skill(skill_id(name.as_str())),
        }
    }
}

/// What [`Store::move_to`] moved: what the daemon asks the Sync server of
/// `from` to remove for good, when `from` is an Account.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Moved {
    /// Where the things lived.
    pub from: AccountChoice,
    /// Where they live now.
    pub to: AccountChoice,
    /// Every Task that moved, by id.
    pub tasks: Vec<TaskId>,
    /// The Project that moved, if a Project did.
    pub projects: Vec<ProjectId>,
    /// Every Automation that moved, by id.
    pub automations: Vec<AutomationId>,
    /// The Skill that moved, if a Skill did.
    pub skills: Vec<SkillName>,
}

/// The scopes a move carries, and the things among them.
#[derive(Default)]
struct Contents {
    scopes: BTreeSet<Scope>,
    tasks: BTreeSet<Uuid>,
    projects: BTreeSet<Uuid>,
    automations: BTreeSet<Uuid>,
    skills: Vec<SkillName>,
}

impl Contents {
    fn task(&mut self, task: Uuid) {
        self.tasks.insert(task);
        self.scopes.insert(Scope::Task(task));
    }

    /// What the daemon is told of the move.
    fn moved(self, from: AccountChoice, to: AccountChoice) -> Moved {
        Moved {
            from,
            to,
            tasks: self.tasks.into_iter().map(TaskId::from_uuid).collect(),
            projects: self
                .projects
                .into_iter()
                .map(ProjectId::from_uuid)
                .collect(),
            automations: self
                .automations
                .into_iter()
                .map(AutomationId::from_uuid)
                .collect(),
            skills: self.skills,
        }
    }

    /// Every thing the move carries that a server keeps track of.
    fn things(&self) -> impl Iterator<Item = Scope> + '_ {
        self.tasks
            .iter()
            .map(|task| Scope::Task(*task))
            .chain(self.projects.iter().map(|project| Scope::Project(*project)))
            .chain(
                self.automations
                    .iter()
                    .map(|automation| Scope::Automation(*automation)),
            )
            .chain(
                self.skills
                    .iter()
                    .map(|name| Scope::Skill(skill_id(name.as_str()))),
            )
    }
}

impl Store {
    /// Moves `thing` to `to`, in one transaction (ADR 0097): copies its
    /// events, by whichever Machine wrote them, into the stream of `to` with
    /// their clocks and payloads, turns the originals into tombstones and
    /// folds it again. A Project takes its Tasks, Automations, Runs and
    /// files with it, and an Automation its Runs and their Tasks. Where
    /// another Machine has a Folder stays behind: it is a path on that
    /// Machine. When the thing lived in an Account, the daemon asks that
    /// Account's server to remove what [`Moved`] lists, and the store
    /// remembers it was removed there.
    ///
    /// # Errors
    ///
    /// [`StoreError::Unwritable`] with a sentence for the user when the log
    /// holds no start of `thing`, it lives in `to` already, this Machine has
    /// no stream of `to`, it is a Task or Automation in a Project, or a Task
    /// it carries is shared. [`StoreError::Database`] when SQLite fails.
    /// Nothing changes then.
    ///
    /// A thing may move back into an Account that removed it for good: the
    /// copies go to its server marked as moved in, which takes the thing
    /// back (ADR 0133).
    pub fn move_to(&mut self, thing: &Thing, to: AccountChoice) -> Result<Moved, StoreError> {
        self.move_to_noting(thing, to, |_| Vec::new())
    }

    /// [`Store::move_to`], and sets the meta pairs `note` makes of what
    /// moved in the same transaction, such as the daemon's note of what it
    /// still has to ask the first server: either both happen or neither.
    /// An empty value removes the key, as in [`Store::append_with_meta`].
    ///
    /// # Errors
    ///
    /// As [`Store::move_to`], and [`StoreError::Unwritable`] for a key the
    /// store keeps for itself.
    pub fn move_to_noting(
        &mut self,
        thing: &Thing,
        to: AccountChoice,
        note: impl FnOnce(&Moved) -> Vec<(String, String)>,
    ) -> Result<Moved, StoreError> {
        let mut streams = self.streams.clone();
        let transaction = self.connection.transaction()?;
        let from = homes::of(&transaction, thing.scope())?
            .ok_or_else(|| unwritable("this Machine doesn't hold the start of it"))?;
        if from == to {
            return Err(unwritable(format!("it lives in {to} already")));
        }
        let stream = streams.of(to).ok_or_else(|| not_signed_in(to))?;
        let contents = contents(&transaction, thing)?;
        refuse(&transaction, &contents)?;
        carry(&transaction, &mut streams, &contents, from, stream)?;
        if let AccountChoice::Account(account) = from {
            record_removals(&transaction, account, contents.things())?;
        }
        let moved = contents.moved(from, to);
        for (key, value) in note(&moved) {
            set_meta(&transaction, &key, &value)?;
        }
        transaction.commit()?;
        self.streams = streams;
        Ok(moved)
    }

    /// Moves `task` into `project`, or out of its Project with `None`, in
    /// one transaction (ADR 0133). A Task moving into a Project that lives
    /// in another Account, or on This Machine only, goes there with it, as
    /// [`Store::move_to`] would take it, and then its `Moved` event is
    /// written. A Task with no message yet on This Machine only stays and
    /// follows its Project with its first message. Returns the `Moved`
    /// event, and what moved when the Task changed where it lives.
    ///
    /// # Errors
    ///
    /// As [`Store::move_to`] for the move to where the Project lives, and
    /// as [`Store::append`] for the event. Nothing changes then.
    pub fn move_task_into(
        &mut self,
        task: TaskId,
        project: Option<ProjectId>,
    ) -> Result<(Recorded, Option<Moved>), StoreError> {
        self.move_task_into_noting(task, project, |_| Vec::new())
    }

    /// [`Store::move_task_into`], and when the Task changes where it lives,
    /// sets the meta pairs `note` makes of what moved in the same
    /// transaction, as [`Store::move_to_noting`] does.
    ///
    /// # Errors
    ///
    /// As [`Store::move_task_into`].
    pub fn move_task_into_noting(
        &mut self,
        task: TaskId,
        project: Option<ProjectId>,
        note: impl FnOnce(&Moved) -> Vec<(String, String)>,
    ) -> Result<(Recorded, Option<Moved>), StoreError> {
        let now = self.clock.now_millis();
        let mut streams = self.streams.clone();
        let transaction = self.connection.transaction()?;
        let from = homes::of(&transaction, Scope::Task(task.uuid()))?;
        let to = match project {
            Some(project) => homes::of(&transaction, Scope::Project(project.uuid()))?,
            None => None,
        };
        let mut moved = None;
        if let (Some(from), Some(to)) = (from, to)
            && from != to
            && route::settled(&transaction, task.uuid(), from)?
        {
            let stream = streams.of(to).ok_or_else(|| not_signed_in(to))?;
            let mut contents = Contents::default();
            contents.task(task.uuid());
            refuse(&transaction, &contents)?;
            carry(&transaction, &mut streams, &contents, from, stream)?;
            if let AccountChoice::Account(account) = from {
                record_removals(&transaction, account, contents.things())?;
            }
            let done = contents.moved(from, to);
            for (key, value) in note(&done) {
                set_meta(&transaction, &key, &value)?;
            }
            moved = Some(done);
        }
        let at = self.last.tick(now);
        let event = TaskEvent::Moved { task, project }.into();
        let recorded = super::write_event(&transaction, &mut streams, at, event, None, None)?;
        transaction.commit()?;
        self.last = at;
        self.streams = streams;
        Ok((recorded, moved))
    }
}

/// Copies the live events of what `contents` carries into `stream`, but
/// where other Machines have Folders, turns all of them into tombstones and
/// folds it all again. A Skill takes only the events `from` wrote: another
/// Account's Skill of the same name shares its scope here, and stays.
fn carry(
    transaction: &Transaction<'_>,
    streams: &mut Streams,
    contents: &Contents,
    from: AccountChoice,
    stream: MachineId,
) -> Result<(), StoreError> {
    let positions = positions(transaction, &contents.scopes)?;
    let mut originals = Vec::new();
    for original in copy::originals(transaction, &positions)? {
        let theirs = !contents.skills.is_empty()
            && homes::writer_account(transaction, original.machine.uuid())?
                != from.account().map(AccountId::uuid);
        if original.is_live() && !theirs {
            originals.push(original);
        }
    }
    let mut carried = Vec::with_capacity(originals.len());
    for original in &originals {
        if !is_another_machines_place(transaction, original)? {
            carried.push(original.clone());
        }
    }
    copy::copy_into(transaction, streams, &carried, stream, Copy::MovedIn)?;
    copy::tombstone_all(transaction, &originals)?;
    copy::rebuild_all(transaction, &contents.scopes)
}

/// Copies into the stream of where each of `touched` lives now the events
/// of it that came through `via` after this Machine moved it out of `via`,
/// and turns them into tombstones here, as the move did with the ones
/// before (ADR 0097). Until `via`'s server takes the removal, its other
/// Machines can still write about the thing, and that would be lost with
/// the removal. A Run's events are left: a Run isn't recorded as removed.
pub(super) fn follow_moves(
    transaction: &Transaction<'_>,
    streams: &mut Streams,
    via: AccountId,
    touched: &BTreeSet<Scope>,
) -> Result<(), StoreError> {
    for scope in touched {
        let Some(home) = homes::of(transaction, *scope)? else {
            continue;
        };
        let Some(stream) = streams.of(home) else {
            continue;
        };
        if home == AccountChoice::Account(via) || !was_removed(transaction, via, *scope)? {
            continue;
        }
        let only = BTreeSet::from([*scope]);
        let positions = super::scope_removal::positions_written_by(transaction, &only, via)?;
        let late: Vec<Original> = copy::originals(transaction, &positions)?
            .into_iter()
            .filter(Original::is_live)
            .collect();
        if late.is_empty() {
            continue;
        }
        let mut carried = Vec::with_capacity(late.len());
        for original in &late {
            if !is_another_machines_place(transaction, original)? {
                carried.push(original.clone());
            }
        }
        copy::copy_into(transaction, streams, &carried, stream, Copy::MovedIn)?;
        copy::tombstone_all(transaction, &late)?;
        copy::rebuild_all(transaction, &only)?;
    }
    Ok(())
}

/// Sets the meta `key` to `value`, or removes it for an empty value.
pub(super) fn set_meta(
    transaction: &Transaction<'_>,
    key: &str,
    value: &str,
) -> Result<(), StoreError> {
    if super::RESERVED_META.contains(&key) {
        return Err(unwritable(format!(
            "the meta key {key:?} belongs to the store"
        )));
    }
    if value.is_empty() {
        transaction.execute("DELETE FROM meta WHERE key = ?1", params![key])?;
    } else {
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
    }
    Ok(())
}

fn unwritable(reason: impl Into<String>) -> StoreError {
    StoreError::Unwritable {
        reason: reason.into(),
    }
}

/// What moving `thing` carries.
fn contents(transaction: &Transaction<'_>, thing: &Thing) -> Result<Contents, StoreError> {
    let mut contents = Contents::default();
    match thing {
        Thing::Task(task) => {
            if route::project_of(transaction, task.uuid())?.is_some() {
                return Err(unwritable(
                    "the Task is in a Project: move the Project, or take the Task out of it first",
                ));
            }
            contents.task(task.uuid());
        }
        Thing::Project(project) => {
            let project = project.uuid();
            contents.projects.insert(project);
            contents.scopes.insert(Scope::Project(project));
            for task in tasks_in_project(transaction, project)? {
                contents.task(task);
            }
            for automation in automations_in_project(transaction, project)? {
                automation_with_runs(transaction, &mut contents, automation)?;
            }
        }
        Thing::Automation(automation) => {
            if let Filed::In(_) = automation_project(transaction, automation.uuid())? {
                return Err(unwritable(
                    "the Automation is in a Project: move the Project, or take the Automation out of it first",
                ));
            }
            automation_with_runs(transaction, &mut contents, automation.uuid())?;
        }
        Thing::Skill(name) => {
            contents
                .scopes
                .insert(Scope::Skill(skill_id(name.as_str())));
            contents.skills.push(name.clone());
        }
    }
    Ok(contents)
}

/// Refuses a move that carries a shared Task: its Collaborators reach it
/// through the Account that started it (ADR 0086).
fn refuse(transaction: &Transaction<'_>, contents: &Contents) -> Result<(), StoreError> {
    for task in &contents.tasks {
        if is_shared(transaction, *task)? {
            return Err(unwritable(format!(
                "the Task {} is shared: remove its Collaborators first",
                TaskId::from_uuid(*task)
            )));
        }
    }
    Ok(())
}

/// Whether `task` has Collaborators, or another Account shared it with
/// this one.
fn is_shared(transaction: &Transaction<'_>, task: Uuid) -> Result<bool, StoreError> {
    Ok(transaction
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM collaborators WHERE task = ?1 AND removed = 0)
                 OR EXISTS (SELECT 1 FROM tasks WHERE id = ?1 AND owner IS NOT NULL)
                 OR EXISTS (SELECT 1 FROM deleted_tasks WHERE id = ?1 AND owner IS NOT NULL)",
        )?
        .query_row(params![key(task)], |row| row.get(0))?)
}

/// Whether `original` says where a Machine other than this one has a
/// Folder: a path on that Machine, which stays behind.
fn is_another_machines_place(
    transaction: &Transaction<'_>,
    original: &Original,
) -> Result<bool, StoreError> {
    let mapping = matches!(
        readable(&original.payload),
        Some((
            StoredEvent::Project(StoredProjectEvent::FolderMapped { .. })
                | StoredEvent::Task(StoredTaskEvent::FolderMapped { .. }),
            _
        ))
    );
    Ok(mapping
        && matches!(
            streams::known(transaction, original.machine)?,
            Known::Source(_) | Known::Unknown
        ))
}

/// The positions of the events of `scopes`.
fn positions(
    transaction: &Transaction<'_>,
    scopes: &BTreeSet<Scope>,
) -> Result<BTreeSet<i64>, StoreError> {
    let mut select = transaction
        .prepare_cached("SELECT position FROM event_scopes WHERE kind = ?1 AND scope = ?2")?;
    let mut positions = BTreeSet::new();
    for scope in scopes {
        let (kind, id) = scope.indexed();
        let rows = select.query_map(params![kind, key(id)], |row| row.get::<_, i64>(0))?;
        for row in rows {
            positions.insert(row?);
        }
    }
    Ok(positions)
}

/// The Tasks in `project`, deleted ones included.
fn tasks_in_project(transaction: &Transaction<'_>, project: Uuid) -> Result<Vec<Uuid>, StoreError> {
    ids(
        transaction,
        "SELECT id FROM tasks WHERE json_extract(record, '$.project') = ?1
         UNION SELECT id FROM deleted_tasks WHERE json_extract(record, '$.project') = ?1",
        &project.to_string(),
    )
}

/// The ids `select` finds, a query of the ids in one column that takes
/// `value` as `?1`.
pub(super) fn ids(
    transaction: &Transaction<'_>,
    select: &str,
    value: &dyn rusqlite::ToSql,
) -> Result<Vec<Uuid>, StoreError> {
    let mut select = transaction.prepare_cached(select)?;
    let rows = select.query_map(params![value], |row| {
        row.get::<_, [u8; 16]>(0).map(Uuid::from_bytes)
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The Automations in `project`: every one ever saved in it, deleted ones
/// included, but those since saved in another Project or none.
fn automations_in_project(
    transaction: &Transaction<'_>,
    project: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    let mut select = transaction.prepare_cached(
        "SELECT DISTINCT event_scopes.scope FROM event_scopes
         JOIN events ON events.position = event_scopes.position
         WHERE event_scopes.kind = ?2
           AND json_extract(events.payload, '$.automation.project') = ?1",
    )?;
    let kind = Scope::Automation(project).indexed().0;
    let rows = select.query_map(params![project.to_string(), kind], |row| {
        row.get::<_, [u8; 16]>(0).map(Uuid::from_bytes)
    })?;
    let mut automations = Vec::new();
    for automation in rows {
        let automation = automation?;
        let filed = automation_project(transaction, automation)?;
        if matches!(filed, Filed::Gone) || filed == Filed::In(project) {
            automations.push(automation);
        }
    }
    Ok(automations)
}

/// Where an Automation is filed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filed {
    /// The projections don't hold it, as for a deleted one.
    Gone,
    /// In no Project.
    Outside,
    /// In this Project.
    In(Uuid),
}

/// Where the Automation is filed now.
fn automation_project(
    transaction: &Transaction<'_>,
    automation: Uuid,
) -> Result<Filed, StoreError> {
    let project: Option<Option<String>> = transaction
        .prepare_cached("SELECT json_extract(record, '$.project') FROM automations WHERE id = ?1")?
        .query_row(params![key(automation)], |row| row.get(0))
        .optional()?;
    Ok(match project {
        None => Filed::Gone,
        Some(None) => Filed::Outside,
        Some(Some(project)) => {
            Filed::In(
                Uuid::try_parse(&project).map_err(|error| StoreError::Corrupt {
                    reason: format!("the Project of an Automation: {error}"),
                })?,
            )
        }
    })
}

/// Adds `automation`, its Runs and their Tasks to `contents`.
fn automation_with_runs(
    transaction: &Transaction<'_>,
    contents: &mut Contents,
    automation: Uuid,
) -> Result<(), StoreError> {
    contents.automations.insert(automation);
    contents.scopes.insert(Scope::Automation(automation));
    let mut select =
        transaction.prepare_cached("SELECT id, task FROM runs WHERE automation = ?1")?;
    let rows = select.query_map(params![key(automation)], |row| {
        Ok((
            row.get::<_, [u8; 16]>(0)?,
            row.get::<_, Option<[u8; 16]>>(1)?,
        ))
    })?;
    for row in rows {
        let (run, task) = row?;
        contents.scopes.insert(Scope::Run(Uuid::from_bytes(run)));
        if let Some(task) = task {
            contents.task(Uuid::from_bytes(task));
        }
    }
    Ok(())
}
