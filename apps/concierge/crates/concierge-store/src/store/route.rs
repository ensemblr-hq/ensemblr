//! Which stream each appended event goes into (ADR 0097): the stream of the
//! Account its thing lives in, and for a Task that gets its first message,
//! the stream of the Account it was picked for.

use std::collections::BTreeSet;

use concierge_core::{AccountChoice, MachineId, TaskId};
use concierge_event::codec::{
    StoredActivity, StoredAuthor, StoredAutomationEvent, StoredEvent, StoredProjectEvent,
    StoredSkillEvent, StoredTaskEvent,
};
use concierge_event::{Event, TaskEvent};
use rusqlite::{OptionalExtension as _, Transaction, params};
use uuid::Uuid;

use super::copy;
use crate::error::StoreError;
use crate::homes;
use crate::projection::key;
use crate::scope::{self, Scope};
use crate::streams::Streams;

const HERE: AccountChoice = AccountChoice::ThisMachineOnly;

/// The error for an Account this Machine has no stream of.
pub(super) fn not_signed_in(account: AccountChoice) -> StoreError {
    StoreError::Unwritable {
        reason: format!("this Machine isn't signed in to the Account {account}"),
    }
}

/// `events`, with an `AccountPicked` after the creation of each Task
/// outside a Project when `account` is an Account: the Task stays on This
/// Machine only until its first message, which moves it there.
pub(super) fn with_picks(
    account: AccountChoice,
    events: impl IntoIterator<Item = Event>,
) -> Vec<Event> {
    let mut all = Vec::new();
    for event in events {
        let pick = match (&event, account) {
            (Event::Task(TaskEvent::Created(task)), AccountChoice::Account(_))
                if task.project().is_none() =>
            {
                Some(Event::Task(TaskEvent::AccountPicked {
                    task: task.id(),
                    account,
                }))
            }
            _ => None,
        };
        all.push(event);
        all.extend(pick);
    }
    all
}

/// The stream `event` goes into: where its thing lives, or for an event
/// that creates one, where `account` says, This Machine only when it says
/// nothing. An event about a thing the log doesn't hold the start of stays
/// on This Machine only, which no server gets.
pub(super) fn stream(
    transaction: &Transaction<'_>,
    streams: &Streams,
    event: &StoredEvent,
    account: Option<AccountChoice>,
) -> Result<MachineId, StoreError> {
    let home = home_of(transaction, event, account)?;
    streams.of(home).ok_or_else(|| not_signed_in(home))
}

fn home_of(
    transaction: &Transaction<'_>,
    event: &StoredEvent,
    account: Option<AccountChoice>,
) -> Result<AccountChoice, StoreError> {
    let Some(scope) = scope::of(event) else {
        return Err(StoreError::Unwritable {
            reason: "the event is about nothing the store keeps".to_owned(),
        });
    };
    let home = homes::of(transaction, scope)?;
    match event {
        StoredEvent::Task(StoredTaskEvent::Created { .. }) => Ok(HERE),
        StoredEvent::Project(StoredProjectEvent::Created { .. }) => {
            created(home, account, "Project")
        }
        StoredEvent::Automation(StoredAutomationEvent::Saved { automation }) => {
            let project = match automation.project() {
                Some(project) => homes::of(transaction, Scope::Project(project))?,
                None => None,
            };
            created(home, project.or(account), "Automation")
        }
        StoredEvent::Skill(StoredSkillEvent::Saved { .. }) => Ok(account.or(home).unwrap_or(HERE)),
        StoredEvent::Automation(StoredAutomationEvent::RunStarted { run }) => Ok(home
            .or(homes::of(transaction, Scope::Automation(run.automation))?)
            .unwrap_or(HERE)),
        StoredEvent::Task(StoredTaskEvent::Moved {
            task,
            project: Some(project),
        }) => {
            refuse_move_across(transaction, *task, *project)?;
            Ok(home.unwrap_or(HERE))
        }
        _ => Ok(home.unwrap_or(HERE)),
    }
}

/// Where a thing an event creates, or saves again, goes: where it lives
/// already, or where `wanted` says.
fn created(
    home: Option<AccountChoice>,
    wanted: Option<AccountChoice>,
    what: &str,
) -> Result<AccountChoice, StoreError> {
    match (home, wanted) {
        (Some(home), Some(wanted)) if home != wanted => Err(StoreError::Unwritable {
            reason: format!("the {what} lives in {home}, not in {wanted}: move it there instead"),
        }),
        (Some(home), _) => Ok(home),
        (None, wanted) => Ok(wanted.unwrap_or(HERE)),
    }
}

/// Refuses moving a Task that lives in one Account into a Project of
/// another. A Task whose conversation hasn't started lives on This Machine
/// only for now and follows its Project, so it may.
fn refuse_move_across(
    transaction: &Transaction<'_>,
    task: Uuid,
    project: Uuid,
) -> Result<(), StoreError> {
    let task_home = homes::of(transaction, Scope::Task(task))?;
    let project_home = homes::of(transaction, Scope::Project(project))?;
    let (Some(task_home), Some(project_home)) = (task_home, project_home) else {
        return Ok(());
    };
    if task_home != project_home && settled(transaction, task, task_home)? {
        return Err(StoreError::Unwritable {
            reason: format!(
                "the Task lives in {task_home} and the Project in {project_home}: \
                 move the Task to {project_home} first"
            ),
        });
    }
    Ok(())
}

/// Whether `task`, which lives in `home`, stays there: it does unless it is
/// on This Machine only with no message yet, and goes where its Project or
/// its pick says with its first message.
pub(super) fn settled(
    transaction: &Transaction<'_>,
    task: Uuid,
    home: AccountChoice,
) -> Result<bool, StoreError> {
    Ok(home != HERE || started(transaction, task)? != Some(false))
}

/// Before `event` starts the conversation of a Task that lives on This
/// Machine only for now, moves the Task into the stream of the Account its
/// Project lives in, or else the one it was picked for (ADR 0097): copies
/// its events there with their clocks and payloads, turns the originals into
/// tombstones and folds it again. A Task picked for This Machine only, or for
/// an Account this Machine has left, stays where it is.
pub(super) fn settle_if_starting(
    transaction: &Transaction<'_>,
    streams: &mut Streams,
    event: &StoredEvent,
) -> Result<(), StoreError> {
    let task = match event {
        StoredEvent::Activity(StoredActivity::Message {
            task,
            author: StoredAuthor::User,
            ..
        })
        | StoredEvent::Task(StoredTaskEvent::SessionStarted { task, .. }) => *task,
        _ => return Ok(()),
    };
    if homes::of(transaction, Scope::Task(task))? != Some(HERE)
        || started(transaction, task)? != Some(false)
    {
        return Ok(());
    }
    let target = match project_of(transaction, task)? {
        Some(project) => homes::of(transaction, Scope::Project(project))?,
        None => homes::pick(transaction, task)?,
    };
    let Some(target @ AccountChoice::Account(_)) = target else {
        return Ok(());
    };
    let Some(to) = streams.of(target) else {
        return Ok(());
    };
    let originals: Vec<_> =
        copy::originals(transaction, &own_events(transaction, streams.local, task)?)?
            .into_iter()
            .filter(copy::Original::is_live)
            .collect();
    let mut touched = copy::copy_into(transaction, streams, &originals, to, copy::Copy::MovedIn)?;
    copy::tombstone_all(transaction, &originals)?;
    touched.insert(Scope::Task(task));
    copy::rebuild_all(transaction, &touched)
}

/// The positions of the events `stream` wrote in `task`.
fn own_events(
    transaction: &Transaction<'_>,
    stream: MachineId,
    task: Uuid,
) -> Result<BTreeSet<i64>, StoreError> {
    let mut select = transaction
        .prepare_cached("SELECT position FROM events WHERE machine = ?1 AND task = ?2")?;
    let rows = select.query_map(params![key(stream.uuid()), key(task)], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Whether `task`'s conversation has started, `None` for a Task the
/// projections don't hold, such as a deleted one.
pub(super) fn started(
    transaction: &Transaction<'_>,
    task: Uuid,
) -> Result<Option<bool>, StoreError> {
    Ok(transaction
        .prepare_cached("SELECT conversation_started FROM tasks WHERE id = ?1")?
        .query_row(params![key(task)], |row| row.get(0))
        .optional()?)
}

/// The Project `task` is in, deleted or not.
pub(super) fn project_of(
    transaction: &Transaction<'_>,
    task: Uuid,
) -> Result<Option<Uuid>, StoreError> {
    let project: Option<Option<String>> = transaction
        .prepare_cached(
            "SELECT json_extract(record, '$.project') FROM tasks WHERE id = ?1
             UNION ALL
             SELECT json_extract(record, '$.project') FROM deleted_tasks WHERE id = ?1
             LIMIT 1",
        )?
        .query_row(params![key(task)], |row| row.get(0))
        .optional()?;
    project
        .flatten()
        .map(|project| {
            Uuid::try_parse(&project).map_err(|error| StoreError::Corrupt {
                reason: format!("the Project of Task {}: {error}", TaskId::from_uuid(task)),
            })
        })
        .transpose()
}
