//! The projections: tables that follow from the log.
//!
//! [`apply`] folds one event into them. Applying every event in log order
//! to empty tables gives the same tables as applying each event as it was
//! appended, which is what lets [`rebuild`] start from nothing. The same
//! holds for the events of one Task, Project, Automation or Run alone, which
//! is what lets a late event rebuild only its own (ADR 0073, [`scope`]).

use std::borrow::Cow;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use concierge_core::Harness;
use concierge_event::codec::{
    StoredActivity, StoredAnsweredQuestion, StoredAuthor, StoredAutomation, StoredAutomationEvent,
    StoredConnectorChoices, StoredEvent, StoredOutputChange, StoredProject, StoredProjectEvent,
    StoredRun, StoredRunOutcome, StoredSkillEvent, StoredTask, StoredTaskEvent, attach, detach,
    from_json, mark, to_json,
};
use concierge_event::{Event, Hlc};

use crate::error::StoreError;
use crate::files;
use crate::homes;
use crate::places::{self, Owner};
use crate::query::{MATCH_END, MATCH_START};
use crate::scope::{self, Entry};
use crate::sharing;

/// Which way of folding events built the projections. Bump it whenever
/// [`apply`] changes what it makes of an event, so [`rebuild_if_stale`]
/// rebuilds databases folded the old way, and a Machine that upgrades picks
/// up the events it couldn't read before (ADR 0011).
const FOLD_VERSION: i64 = 25;

/// What the log's `payload` says, if this version can read it: the event as
/// the projections fold it, and as the domain has it. That is not so for
/// text that isn't JSON, a group or kind this version doesn't know, or a
/// value the domain refuses, such as a relative Folder or an empty title.
/// Such an event stays in the log and changes nothing, on every Machine, so
/// no reader fails on it (ADR 0011).
pub(crate) fn readable(payload: &str) -> Option<(StoredEvent, Event)> {
    let stored = from_json::<StoredEvent>(payload).ok()?;
    let event = stored.to_event().ok()??;
    Some((stored, event))
}

/// Whether an event of another Account, stored under the Task `claimed`, is
/// about no Task or another one, and so isn't taken in.
pub(crate) fn strays(decoded: &Event, claimed: Option<Uuid>) -> bool {
    decoded
        .task()
        .is_none_or(|task| Some(task.uuid()) != claimed)
}

/// Rebuilds the projections when a different [`FOLD_VERSION`] built them,
/// or when nothing has recorded one yet. Calls the one-time guard before
/// rebuilding projections and search, including on a current schema.
pub(crate) fn rebuild_if_stale(
    connection: &mut Connection,
    before_rebuild: impl FnOnce() -> Result<(), Box<dyn std::error::Error + Send + Sync>>,
) -> Result<(), StoreError> {
    let built: Option<String> = connection
        .query_row(
            "SELECT value FROM meta WHERE key = 'projections'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if built.as_deref() == Some(FOLD_VERSION.to_string().as_str()) {
        return Ok(());
    }
    before_rebuild().map_err(StoreError::BeforeMigration)?;
    let transaction = connection.transaction()?;
    rebuild(&transaction)?;
    transaction.commit()?;
    Ok(())
}

/// Empties every projection and folds the whole log back into them, in
/// log order. An event this version can't read, whether its group or kind
/// is new or one of its values is, changes nothing (ADR 0011).
pub(crate) fn rebuild(transaction: &Transaction<'_>) -> Result<(), StoreError> {
    transaction.execute_batch(
        "DELETE FROM projects;
         DELETE FROM tasks;
         DELETE FROM deleted_tasks;
         DELETE FROM automations;
         DELETE FROM skills;
         DELETE FROM runs;
         DELETE FROM outputs;
         DELETE FROM search;
         DELETE FROM event_scopes;
         DELETE FROM folders;
         DELETE FROM folder_places;
         DELETE FROM scratch_files;
         DELETE FROM session_parts;
         DELETE FROM project_files;
         DELETE FROM project_blobs;
         DELETE FROM collaborators;
         DELETE FROM homes;
         DELETE FROM home_arrivals;
         DELETE FROM picks;",
    )?;
    let mut statement = transaction.prepare(
        "SELECT position, hlc, payload, machine, sequence, task FROM events
         ORDER BY hlc, machine, sequence",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let entry = Entry {
            position: row.get(0)?,
            at: hlc(row.get(1)?)?,
            machine: Uuid::from_bytes(row.get(3)?),
            sequence: row.get(4)?,
        };
        if let Some((event, decoded)) = readable(&row.get::<_, String>(2)?) {
            // What ingest refused to take from another Account, an event
            // stored before this version could read it still mustn't reach.
            let claimed = row.get::<_, Option<[u8; 16]>>(5)?.map(Uuid::from_bytes);
            if sharing::account_of(transaction, entry.machine)?.is_some()
                && strays(&decoded, claimed)
            {
                continue;
            }
            fold(transaction, entry, &event)?;
        }
    }
    transaction.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('projections', ?1)",
        params![FOLD_VERSION.to_string()],
    )?;
    Ok(())
}

/// Reads a packed HLC from the database.
pub(crate) fn hlc(packed: i64) -> Result<Hlc, StoreError> {
    Hlc::from_packed(packed).ok_or_else(|| StoreError::Corrupt {
        reason: format!("negative clock reading {packed}"),
    })
}

/// Folds an event new to the log, at `entry`, on top of everything applied
/// before it: files it under the thing it is about, then applies it.
pub(crate) fn fold(
    transaction: &Transaction<'_>,
    entry: Entry,
    event: &StoredEvent,
) -> Result<(), StoreError> {
    ensemblr_log::fold_local(transaction, &mut scope::Fold, entry, event)
}

/// Folds the event at `position`, stamped `at` and recorded by `machine`,
/// into the projections. Of another Account's events, only what belongs to
/// a Task it shares counts ([`sharing::admits`]).
pub(crate) fn apply(
    transaction: &Transaction<'_>,
    position: i64,
    at: Hlc,
    machine: Uuid,
    event: &StoredEvent,
) -> Result<(), StoreError> {
    if !sharing::admits(transaction, machine, event)? {
        return Ok(());
    }
    homes::note(transaction, position, machine, event)?;
    match event {
        StoredEvent::Project(event) => apply_project(transaction, machine, event),
        StoredEvent::Task(event) => apply_task(transaction, at, machine, event),
        StoredEvent::Activity(activity) => {
            apply_activity(transaction, position, at, machine, activity)
        }
        StoredEvent::Automation(event) => apply_automation(transaction, at, machine, event),
        StoredEvent::Skill(event) => apply_skill(transaction, event),
        StoredEvent::Files(_) => files::apply(transaction, at, machine, event),
        StoredEvent::Tombstone { .. } | StoredEvent::Unknown => Ok(()),
    }
}

fn apply_project(
    transaction: &Transaction<'_>,
    machine: Uuid,
    event: &StoredProjectEvent,
) -> Result<(), StoreError> {
    match event {
        StoredProjectEvent::Created { project } => {
            create_project(transaction, project)?;
            places::created(
                transaction,
                Owner::Project(project.id),
                &project.folders,
                machine,
            )
        }
        StoredProjectEvent::Renamed { project, name } => {
            change_project(transaction, *project, |stored| StoredProject {
                name: name.clone(),
                ..stored
            })
        }
        StoredProjectEvent::FolderAttached {
            project,
            folder,
            mode,
        } => {
            change_project(transaction, *project, |stored| StoredProject {
                folders: attach(&stored.folders, folder.clone()),
                read_only: mark(&stored.read_only, folder, *mode),
                ..stored
            })?;
            places::attached(transaction, Owner::Project(*project), folder, machine)
        }
        StoredProjectEvent::FolderModeChanged {
            project,
            folder,
            mode,
        } => change_project(transaction, *project, |stored| StoredProject {
            read_only: mark(&stored.read_only, folder, *mode),
            ..stored
        }),
        StoredProjectEvent::FolderDetached { project, folder } => {
            change_project(transaction, *project, |stored| StoredProject {
                folders: detach(&stored.folders, folder),
                read_only: detach(&stored.read_only, folder),
                ..stored
            })?;
            places::detached(transaction, Owner::Project(*project), folder)
        }
        StoredProjectEvent::Placed { project, rank } => {
            transaction.execute(
                "UPDATE projects SET rank = ?2 WHERE id = ?1",
                params![key(*project), rank],
            )?;
            Ok(())
        }
        StoredProjectEvent::Deleted { project } => {
            transaction.execute(
                "UPDATE projects SET deleted = 1 WHERE id = ?1",
                params![key(*project)],
            )?;
            Ok(())
        }
        StoredProjectEvent::ConnectorsChanged { project, choices } => {
            set_connectors(transaction, "projects", *project, choices)
        }
        StoredProjectEvent::FolderMapped {
            project,
            folder,
            path,
        } => places::mapped(
            transaction,
            Owner::Project(*project),
            folder,
            path.as_deref(),
            machine,
        ),
        StoredProjectEvent::EnsemblrProjectsSet { project, projects } => {
            change_project(transaction, *project, |stored| StoredProject {
                ensemblr_projects: projects.clone(),
                ..stored
            })
        }
        StoredProjectEvent::Unknown => Ok(()),
    }
}

fn apply_task(
    transaction: &Transaction<'_>,
    at: Hlc,
    machine: Uuid,
    event: &StoredTaskEvent,
) -> Result<(), StoreError> {
    match event {
        StoredTaskEvent::Created { task } => apply_task_created(transaction, at, machine, task),
        StoredTaskEvent::Renamed { task, title } => rename_task(transaction, *task, title),
        StoredTaskEvent::Pinned { task, rank } => set_pinned(transaction, *task, Some(*rank)),
        StoredTaskEvent::Unpinned { task } => set_pinned(transaction, *task, None),
        StoredTaskEvent::Placed { task, place } => set_place(transaction, *task, *place),
        StoredTaskEvent::Moved { task, project } => {
            rewrite_task(transaction, *task, |stored| StoredTask {
                project: *project,
                ..stored
            })
        }
        StoredTaskEvent::FolderAttached { .. }
        | StoredTaskEvent::FolderModeChanged { .. }
        | StoredTaskEvent::FolderDetached { .. }
        | StoredTaskEvent::FolderMapped { .. } => {
            apply_task_folders(transaction, at, machine, event)
        }
        StoredTaskEvent::AccessChanged { .. }
        | StoredTaskEvent::ApprovalModeChanged { .. }
        | StoredTaskEvent::ModelChanged { .. }
        | StoredTaskEvent::ThinkingLevelChanged { .. }
        | StoredTaskEvent::ConnectorsChanged { .. }
        | StoredTaskEvent::EnsemblrProjectsSet { .. } => apply_task_setting(transaction, at, event),
        StoredTaskEvent::SessionStarted { task, session } => {
            rewrite_task(transaction, *task, |stored| StoredTask {
                claude_session: *session,
                ..stored
            })?;
            start_conversation(transaction, *task)
        }
        StoredTaskEvent::HarnessChanged { .. } => change_harness(transaction, at, machine, event),
        StoredTaskEvent::AccountPicked { task, account } => {
            homes::picked(transaction, *task, *account)
        }
        StoredTaskEvent::Archived { task } => set_archived(transaction, *task, true),
        StoredTaskEvent::Unarchived { task } => set_archived(transaction, *task, false),
        StoredTaskEvent::Deleted { task } => delete_task(transaction, *task, at),
        StoredTaskEvent::CollaboratorInvited { .. }
        | StoredTaskEvent::CollaboratorRemoved { .. } => apply_task_sharing(transaction, at, event),
        StoredTaskEvent::Unknown => Ok(()),
    }
}

/// A Task's start: as recorded on this Account's Machines, or as a
/// Collaborator's Task when another Account's Machine started it.
fn apply_task_created(
    transaction: &Transaction<'_>,
    at: Hlc,
    machine: Uuid,
    task: &StoredTask,
) -> Result<(), StoreError> {
    match sharing::started_elsewhere(transaction, machine, task)? {
        Some((theirs, owner, email)) => {
            create_task(transaction, &theirs, at)?;
            sharing::set_owner(transaction, task.id, owner, &email)?;
        }
        None => create_task(transaction, task, at)?,
    }
    places::created(transaction, Owner::Task(task.id), &task.folders, machine)
}

/// The events that change what a Task runs with: its Access level,
/// Approval mode, model, thinking level, Connectors and linked Ensemblr
/// Projects.
fn apply_task_setting(
    transaction: &Transaction<'_>,
    at: Hlc,
    event: &StoredTaskEvent,
) -> Result<(), StoreError> {
    match event {
        StoredTaskEvent::AccessChanged { task, access } => {
            change_task(transaction, *task, at, |stored| StoredTask {
                access: *access,
                ..stored
            })
        }
        StoredTaskEvent::ApprovalModeChanged {
            task,
            approval_mode,
        } => change_task(transaction, *task, at, |stored| StoredTask {
            approval_mode: *approval_mode,
            ..stored
        }),
        StoredTaskEvent::ModelChanged { task, model } => {
            change_task(transaction, *task, at, |stored| StoredTask {
                model: model.clone(),
                ..stored
            })
        }
        StoredTaskEvent::ThinkingLevelChanged { task, level } => {
            change_task(transaction, *task, at, |stored| StoredTask {
                thinking_level: level.clone(),
                ..stored
            })
        }
        StoredTaskEvent::ConnectorsChanged { task, choices } => {
            set_connectors(transaction, "tasks", *task, choices)?;
            touch(transaction, *task, at)
        }
        StoredTaskEvent::EnsemblrProjectsSet { task, projects } => {
            change_task(transaction, *task, at, |stored| StoredTask {
                ensemblr_projects: projects.clone(),
                ..stored
            })
        }
        _ => Ok(()),
    }
}

/// Moves the Task to another Harness, unless its conversation has
/// started: then its Harness is fixed, on every Machine alike (ADR 0088).
/// It starts on the model and thinking level the event names when this
/// Account's `machine` wrote it, and on the Harness's defaults in a
/// Collaborator's copy, whose model is its own.
fn change_harness(
    transaction: &Transaction<'_>,
    at: Hlc,
    machine: Uuid,
    event: &StoredTaskEvent,
) -> Result<(), StoreError> {
    let StoredTaskEvent::HarnessChanged {
        task,
        harness,
        model,
        level,
    } = event
    else {
        return Ok(());
    };
    let started: Option<bool> = transaction
        .prepare_cached("SELECT conversation_started FROM tasks WHERE id = ?1")?
        .query_row(params![key(*task)], |row| row.get(0))
        .optional()?;
    if started != Some(false) {
        return Ok(());
    }
    let (model, level) = if sharing::account_of(transaction, machine)?.is_some() {
        (None, None)
    } else {
        (model.clone(), level.clone())
    };
    // Claude Code is written as no word, as a Task created on it is.
    let harness = (harness != Harness::ClaudeCode.word()).then(|| harness.clone());
    change_task(transaction, *task, at, |stored| StoredTask {
        harness,
        model,
        thinking_level: level,
        ..stored
    })
}

/// Marks the Task's conversation as started: it had a message from the
/// user, or its Harness started a session.
fn start_conversation(transaction: &Transaction<'_>, task: Uuid) -> Result<(), StoreError> {
    transaction
        .prepare_cached("UPDATE tasks SET conversation_started = 1 WHERE id = ?1")?
        .execute(params![key(task)])?;
    Ok(())
}

/// The events that change who a Task's Collaborators are (ADR 0066).
fn apply_task_sharing(
    transaction: &Transaction<'_>,
    at: Hlc,
    event: &StoredTaskEvent,
) -> Result<(), StoreError> {
    match event {
        StoredTaskEvent::CollaboratorInvited {
            task,
            account,
            email,
            public_key,
        } => {
            sharing::invite(transaction, *task, *account, email, public_key.as_deref())?;
            touch(transaction, *task, at)
        }
        StoredTaskEvent::CollaboratorRemoved {
            task,
            account,
            epoch,
            ..
        } => {
            // A removal of a Collaborator moves the Task's key on to the
            // epoch it names (ADR 0098), never back: two Machines that
            // remove Collaborators at once both sealed the same next key,
            // so the Task moves on once. A removal from before epochs were
            // named moves it on by one, unless the Collaborator was removed
            // already.
            let removed = sharing::remove(transaction, *task, *account)?;
            match epoch {
                Some(epoch) => {
                    transaction
                        .prepare_cached("UPDATE tasks SET epoch = max(epoch, ?2) WHERE id = ?1")?
                        .execute(params![key(*task), epoch])?;
                }
                None if removed => {
                    transaction
                        .prepare_cached("UPDATE tasks SET epoch = epoch + 1 WHERE id = ?1")?
                        .execute(params![key(*task)])?;
                }
                None => {}
            }
            touch(transaction, *task, at)
        }
        _ => Ok(()),
    }
}

/// The events that change which Folders a Task has, and where each Machine
/// has them.
fn apply_task_folders(
    transaction: &Transaction<'_>,
    at: Hlc,
    machine: Uuid,
    event: &StoredTaskEvent,
) -> Result<(), StoreError> {
    match event {
        StoredTaskEvent::FolderAttached { task, folder, mode } => {
            change_task(transaction, *task, at, |stored| StoredTask {
                folders: attach(&stored.folders, folder.clone()),
                read_only: mark(&stored.read_only, folder, *mode),
                ..stored
            })?;
            places::attached(transaction, Owner::Task(*task), folder, machine)
        }
        StoredTaskEvent::FolderModeChanged { task, folder, mode } => {
            change_task(transaction, *task, at, |stored| StoredTask {
                read_only: mark(&stored.read_only, folder, *mode),
                ..stored
            })
        }
        // A detach keeps the Task's mark, so attaching the Folder again
        // never makes it writable behind the user's back (ADR 0093).
        StoredTaskEvent::FolderDetached { task, folder } => {
            change_task(transaction, *task, at, |stored| StoredTask {
                folders: detach(&stored.folders, folder),
                ..stored
            })?;
            places::detached(transaction, Owner::Task(*task), folder)
        }
        StoredTaskEvent::FolderMapped { task, folder, path } => places::mapped(
            transaction,
            Owner::Task(*task),
            folder,
            path.as_deref(),
            machine,
        ),
        _ => Ok(()),
    }
}

fn apply_activity(
    transaction: &Transaction<'_>,
    position: i64,
    at: Hlc,
    machine: Uuid,
    activity: &StoredActivity,
) -> Result<(), StoreError> {
    let (task, searchable) = match activity {
        StoredActivity::Message {
            task, author, text, ..
        } => {
            // The user writing in a Task brings it to the top of its list,
            // and fixes its Harness (ADR 0088).
            if *author == StoredAuthor::User {
                set_place(transaction, *task, at.to_packed())?;
                start_conversation(transaction, *task)?;
            }
            (task, Some(Cow::Borrowed(text.as_str())))
        }
        StoredActivity::ToolFinished { task, output, .. } => {
            (task, Some(Cow::Borrowed(output.as_str())))
        }
        StoredActivity::QuestionsAnswered {
            task, questions, ..
        } => (
            task,
            Some(Cow::Owned(StoredAnsweredQuestion::searchable(questions))),
        ),
        StoredActivity::ToolCalled { task, .. }
        | StoredActivity::Notice { task, .. }
        | StoredActivity::CommandOutput { task, .. }
        | StoredActivity::PermissionAsked { task, .. } => (task, None),
        StoredActivity::OutputRecorded { task, path, change } => {
            record_output(transaction, *task, path, *change, machine)?;
            (task, None)
        }
        StoredActivity::Unknown => return Ok(()),
    };
    if let Some(text) = searchable {
        index(transaction, position, *task, &text)?;
    }
    touch(transaction, *task, at)
}

fn apply_automation(
    transaction: &Transaction<'_>,
    at: Hlc,
    machine: Uuid,
    event: &StoredAutomationEvent,
) -> Result<(), StoreError> {
    match event {
        StoredAutomationEvent::Saved { automation } => save_automation(transaction, automation),
        StoredAutomationEvent::Deleted { automation } => {
            transaction.execute(
                "DELETE FROM automations WHERE id = ?1",
                params![key(*automation)],
            )?;
            Ok(())
        }
        StoredAutomationEvent::Placed { automation, rank } => {
            transaction.execute(
                "UPDATE automations SET rank = ?2 WHERE id = ?1",
                params![key(*automation), rank],
            )?;
            Ok(())
        }
        StoredAutomationEvent::ConnectorsChanged {
            automation,
            choices,
        } => set_connectors(transaction, "automations", *automation, choices),
        StoredAutomationEvent::RunStarted { run } => start_run(transaction, run, at, machine),
        StoredAutomationEvent::RunEnded { run, outcome } => end_run(transaction, *run, *outcome),
        StoredAutomationEvent::Unknown => Ok(()),
    }
}

fn apply_skill(transaction: &Transaction<'_>, event: &StoredSkillEvent) -> Result<(), StoreError> {
    match event {
        // A new Skill starts turned on; a saved one keeps its flag.
        StoredSkillEvent::Saved { name, text } => {
            transaction
                .prepare_cached(
                    "INSERT INTO skills (id, name, text, enabled) VALUES (?1, ?2, ?3, 1)
                     ON CONFLICT (id) DO UPDATE SET text = excluded.text",
                )?
                .execute(params![key(scope::skill_id(name)), name, text])?;
        }
        StoredSkillEvent::Enabled { name, enabled } => {
            transaction
                .prepare_cached("UPDATE skills SET enabled = ?2 WHERE id = ?1")?
                .execute(params![key(scope::skill_id(name)), enabled])?;
        }
        StoredSkillEvent::Deleted { name } => {
            transaction
                .prepare_cached("DELETE FROM skills WHERE id = ?1")?
                .execute(params![key(scope::skill_id(name))])?;
        }
        StoredSkillEvent::Unknown => {}
    }
    Ok(())
}

/// Keeps `choices` in the `connectors` column of the row of `table` with
/// `id`, `NULL` for choices that say nothing.
fn set_connectors(
    transaction: &Transaction<'_>,
    table: &str,
    id: Uuid,
    choices: &StoredConnectorChoices,
) -> Result<(), StoreError> {
    let choices = if choices.is_empty() {
        None
    } else {
        Some(json(choices)?)
    };
    transaction.execute(
        &format!("UPDATE {table} SET connectors = ?2 WHERE id = ?1"),
        params![key(id), choices],
    )?;
    Ok(())
}

/// Gives `task` its title. A title isn't activity: see
/// [`Event::is_activity`](crate::Event::is_activity).
fn rename_task(transaction: &Transaction<'_>, task: Uuid, title: &str) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE tasks SET title = ?2 WHERE id = ?1",
        params![key(task), title],
    )?;
    Ok(())
}

/// Pins `task` at `rank`, or unpins it with `None`.
fn set_pinned(
    transaction: &Transaction<'_>,
    task: Uuid,
    rank: Option<i64>,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE tasks SET pinned = ?2 WHERE id = ?1",
        params![key(task), rank],
    )?;
    Ok(())
}

/// Puts `task` at `place` in its list, the highest first. Placing isn't
/// activity: see [`Event::is_activity`](crate::Event::is_activity).
fn set_place(transaction: &Transaction<'_>, task: Uuid, place: i64) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE tasks SET place = ?2 WHERE id = ?1",
        params![key(task), place],
    )?;
    Ok(())
}

/// Moves `task` from the Tasks to the deleted Tasks, marked deleted `at`,
/// and forgets what search finds of it (ADR 0030). Its Outputs stay, so
/// Storage still lists the files it left (ADR 0051).
fn delete_task(transaction: &Transaction<'_>, task: Uuid, at: Hlc) -> Result<(), StoreError> {
    let task = key(task);
    transaction.execute(
        "INSERT OR REPLACE INTO deleted_tasks
             (id, title, created, last_activity, deleted, record, owner)
         SELECT id, title, created, last_activity, ?2, record, owner FROM tasks WHERE id = ?1",
        params![task, at.to_packed()],
    )?;
    scope::forget_search(transaction, task)?;
    transaction.execute("DELETE FROM tasks WHERE id = ?1", params![task])?;
    Ok(())
}

fn create_project(
    transaction: &Transaction<'_>,
    project: &StoredProject,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT OR REPLACE INTO projects (id, name, record) VALUES (?1, ?2, ?3)",
        params![key(project.id), project.name, json(project)?],
    )?;
    Ok(())
}

fn create_task(
    transaction: &Transaction<'_>,
    task: &StoredTask,
    at: Hlc,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT OR REPLACE INTO tasks
         (id, title, archived, created, last_activity, record, pinned, place)
         VALUES (?1, NULL, 0, ?2, ?2, ?3, NULL, ?2)",
        params![key(task.id), at.to_packed(), json(task)?],
    )?;
    Ok(())
}

/// Writes `automation` down, keeping the place the user gave it.
fn save_automation(
    transaction: &Transaction<'_>,
    automation: &StoredAutomation,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT INTO automations (id, name, record) VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, record = excluded.record",
        params![key(automation.id), automation.name(), json(automation)?],
    )?;
    Ok(())
}

fn start_run(
    transaction: &Transaction<'_>,
    run: &StoredRun,
    at: Hlc,
    machine: Uuid,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT OR REPLACE INTO runs (id, automation, started, record, machine, task)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            key(run.id),
            key(run.automation),
            at.to_packed(),
            json(run)?,
            key(machine),
            key(run.task)
        ],
    )?;
    Ok(())
}

/// Records how `run` ended, unless it already has an outcome: the first
/// `RunEnded` counts. A Run the store hasn't seen start, or an outcome this
/// version doesn't know, changes nothing.
fn end_run(
    transaction: &Transaction<'_>,
    run: Uuid,
    outcome: StoredRunOutcome,
) -> Result<(), StoreError> {
    let Some(outcome) = outcome.spelled() else {
        return Ok(());
    };
    transaction.execute(
        "UPDATE runs SET outcome = ?2 WHERE id = ?1 AND outcome IS NULL",
        params![key(run), outcome],
    )?;
    Ok(())
}

/// The bytes a UUID is stored as. Byte order matches `Uuid`'s own order.
pub(crate) fn key(id: Uuid) -> [u8; 16] {
    id.into_bytes()
}

fn json<T: Serialize>(value: &T) -> Result<String, StoreError> {
    Ok(to_json(value)?)
}

/// Rewrites the record in `select`'s row through `change`. An id with no
/// row is an event about something this Machine hasn't seen created, and
/// changes nothing.
fn change_record<T: Serialize + DeserializeOwned>(
    transaction: &Transaction<'_>,
    select: &str,
    update: &str,
    id: Uuid,
    change: impl FnOnce(T) -> T,
) -> Result<Option<T>, StoreError> {
    let record: Option<String> = transaction
        .query_row(select, params![key(id)], |row| row.get(0))
        .optional()?;
    let Some(record) = record else {
        return Ok(None);
    };
    let changed = change(from_json(&record)?);
    transaction.execute(update, params![key(id), json(&changed)?])?;
    Ok(Some(changed))
}

fn change_project(
    transaction: &Transaction<'_>,
    project: Uuid,
    change: impl FnOnce(StoredProject) -> StoredProject,
) -> Result<(), StoreError> {
    let changed = change_record(
        transaction,
        "SELECT record FROM projects WHERE id = ?1",
        "UPDATE projects SET record = ?2 WHERE id = ?1",
        project,
        change,
    )?;
    if let Some(changed) = changed {
        transaction.execute(
            "UPDATE projects SET name = ?2 WHERE id = ?1",
            params![key(project), changed.name],
        )?;
    }
    Ok(())
}

/// Changes `task`'s record through `change`, which is activity in it.
fn change_task(
    transaction: &Transaction<'_>,
    task: Uuid,
    at: Hlc,
    change: impl FnOnce(StoredTask) -> StoredTask,
) -> Result<(), StoreError> {
    rewrite_task(transaction, task, change)?;
    touch(transaction, task, at)
}

/// Changes `task`'s record through `change` without marking it active.
fn rewrite_task(
    transaction: &Transaction<'_>,
    task: Uuid,
    change: impl FnOnce(StoredTask) -> StoredTask,
) -> Result<(), StoreError> {
    change_record(
        transaction,
        "SELECT record FROM tasks WHERE id = ?1",
        "UPDATE tasks SET record = ?2 WHERE id = ?1",
        task,
        change,
    )?;
    Ok(())
}

/// Marks `task` as active at `at`.
fn touch(transaction: &Transaction<'_>, task: Uuid, at: Hlc) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE tasks SET last_activity = max(last_activity, ?2) WHERE id = ?1",
        params![key(task), at.to_packed()],
    )?;
    Ok(())
}

fn set_archived(
    transaction: &Transaction<'_>,
    task: Uuid,
    archived: bool,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE tasks SET archived = ?2 WHERE id = ?1",
        params![key(task), archived],
    )?;
    Ok(())
}

/// Puts `text` in the search index unless `task` was deleted: a message
/// another Machine wrote offline folds after the delete and mustn't be found.
fn index(
    transaction: &Transaction<'_>,
    position: i64,
    task: Uuid,
    text: &str,
) -> Result<(), StoreError> {
    // The snippet marks matches with these two characters, so text that
    // already holds them, such as a binary file a tool printed, would split
    // wrongly. The log keeps the original.
    let text = text.replace([MATCH_START, MATCH_END], " ");
    transaction.execute(
        "INSERT INTO search (rowid, text) SELECT ?1, ?2
         WHERE NOT EXISTS (SELECT 1 FROM deleted_tasks WHERE id = ?3)",
        params![position, text, key(task)],
    )?;
    Ok(())
}

/// Records that `machine` made or changed the file at `path` in `task`. It
/// is the Machine the file is on, until another says it changed it too.
fn record_output(
    transaction: &Transaction<'_>,
    task: Uuid,
    path: &Path,
    change: StoredOutputChange,
    machine: Uuid,
) -> Result<(), StoreError> {
    let path = path.to_str().ok_or_else(|| StoreError::Corrupt {
        reason: format!("Output path {} isn't UTF-8", path.display()),
    })?;
    let earlier: Option<String> = transaction
        .query_row(
            "SELECT change FROM outputs WHERE task = ?1 AND path = ?2",
            params![key(task), path],
            |row| row.get(0),
        )
        .optional()?;
    let change = match earlier {
        Some(earlier) => StoredOutputChange::from_spelled(&earlier)?.then(change),
        None => change,
    };
    transaction.execute(
        "INSERT OR REPLACE INTO outputs (task, path, change, machine) VALUES (?1, ?2, ?3, ?4)",
        params![key(task), path, change.spelled(), key(machine)],
    )?;
    Ok(())
}
