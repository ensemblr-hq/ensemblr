//! Reads: the projections, a Task's history a page at a time, and search.

use std::collections::BTreeSet;

use concierge_core::{
    Access, Automation, AutomationId, ConnectorChoices, MachineId, Name, Output, Project,
    ProjectId, Run, RunOutcome, Skill, SkillName, Task, TaskId,
};
use rusqlite::{Connection, Params, Row, params};
use uuid::Uuid;

use concierge_event::codec::{
    StoredAutomation, StoredEvent, StoredOutputChange, StoredProject, StoredRun, StoredRunOutcome,
    StoredTask, from_json,
};
use concierge_event::{Event, EventId, Hlc, PermissionOutcome, Recorded, TaskActivity, TaskEvent};

use crate::error::StoreError;
use crate::projection::{hlc, key};

/// The most entries one page of history or search holds.
pub const MAX_PAGE: usize = 500;

/// A Task as the sidebar lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSummary {
    /// The Task.
    pub task: Task,
    /// Its title, once it has one.
    pub title: Option<Name>,
    /// Whether the user archived it.
    pub archived: bool,
    /// When it started.
    pub created: Hlc,
    /// When anything last happened in it.
    pub last_activity: Hlc,
    /// Where it sits among the pinned Tasks, the lowest rank first, or
    /// `None` when it isn't pinned.
    pub pinned: Option<i64>,
    /// Where it sits among the unpinned Tasks of its list, the highest
    /// first: when it started or when the user last wrote in it, or where
    /// the user dragged it since, whichever came last.
    pub place: i64,
    /// Whether its conversation has started: it had a message from the
    /// user, or its Harness started a session. Its Harness is fixed from
    /// then on (ADR 0088).
    pub conversation_started: bool,
    /// Whether another Account started it and shares it with this one
    /// (ADR 0086).
    pub shared_with_this_account: bool,
}

/// A Task the user deleted, as Storage lists it (ADR 0051).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedTask {
    /// The Task as it was when it was deleted.
    pub task: Task,
    /// Its title, if it had one.
    pub title: Option<Name>,
    /// When it started.
    pub created: Hlc,
    /// When anything last happened in it before it was deleted.
    pub last_activity: Hlc,
    /// When it was deleted.
    pub deleted: Hlc,
    /// Whether another Account started it and shared it with this one.
    pub shared_with_this_account: bool,
}

/// An Output with the Machine that recorded it last, which is where the
/// file is (ADR 0076).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedOutput {
    /// The Output.
    pub output: Output,
    /// The Machine whose Task activity last made or changed the file.
    pub machine: MachineId,
}

/// A Run as the Automation's history lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunSummary {
    /// The Run.
    pub run: Run,
    /// When it started.
    pub started: Hlc,
    /// How it ended, or `None` while it is still running or if nothing
    /// ever recorded its end.
    pub outcome: Option<RunOutcome>,
    /// Whether the Run's Task is gone: deleted, or never recorded. The Run
    /// outlives it, without its conversation.
    pub task_deleted: bool,
}

/// Where a page of history stops: the oldest event on it. The next page
/// starts with the event just before this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cursor {
    /// When the event was written.
    pub at: Hlc,
    /// The event.
    pub id: EventId,
}

/// One page of a Task's history, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPage {
    /// The events on this page, newest first.
    pub entries: Vec<Recorded>,
    /// Where the next, older page starts, or `None` on the oldest page.
    pub older: Option<Cursor>,
}

/// One result of a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// The Task the match is in.
    pub task: TaskId,
    /// The message or tool output that matched.
    pub event: EventId,
    /// When that event was written.
    pub at: Hlc,
    /// The text around the match, with the matching words picked out.
    pub snippet: Vec<SnippetPart>,
}

/// A piece of a search snippet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnippetPart {
    /// Text around the match. An ellipsis marks text left out.
    Text(String),
    /// A word that matched the search.
    Match(String),
}

/// How many of the most recent matches a search ranks. A word rarer than
/// this is ranked over the whole history.
const RANKED_MATCHES: i64 = 2_000;

/// Marks where a match starts and ends in SQLite's snippet. The search
/// index blanks both out of the text it holds, so only SQLite puts them
/// there.
pub(crate) const MATCH_START: char = '\u{2}';
pub(crate) const MATCH_END: char = '\u{3}';

/// Every row `sql` selects, read back through `decode`.
pub(crate) fn collect<T>(
    connection: &Connection,
    sql: &str,
    parameters: impl Params,
    mut decode: impl FnMut(&Row<'_>) -> Result<T, StoreError>,
) -> Result<Vec<T>, StoreError> {
    let mut statement = connection.prepare_cached(sql)?;
    let mut rows = statement.query(parameters)?;
    let mut all = Vec::new();
    while let Some(row) = rows.next()? {
        all.push(decode(row)?);
    }
    Ok(all)
}

/// The first row `sql` selects, read back through `decode`, or `None`
/// when it selects none.
fn first<T>(
    connection: &Connection,
    sql: &str,
    parameters: impl Params,
    decode: impl FnOnce(&Row<'_>) -> Result<T, StoreError>,
) -> Result<Option<T>, StoreError> {
    let mut statement = connection.prepare_cached(sql)?;
    let mut rows = statement.query(parameters)?;
    rows.next()?.map(decode).transpose()
}

/// The JSON record in a row's first column.
fn record<T: for<'de> serde::Deserialize<'de>>(row: &Row<'_>) -> Result<T, StoreError> {
    Ok(from_json(&row.get::<_, String>(0)?)?)
}

/// The order the sidebar lists Projects in: the ones the user placed by
/// rank, then the rest by name.
const PROJECT_ORDER: &str = "rank IS NULL, rank, name COLLATE NOCASE, id";

pub(crate) fn projects(connection: &Connection) -> Result<Vec<Project>, StoreError> {
    collect(
        connection,
        &format!("SELECT record FROM projects WHERE deleted = 0 ORDER BY {PROJECT_ORDER}"),
        [],
        |row| Ok(record::<StoredProject>(row)?.to_project()?),
    )
}

pub(crate) fn project_ranks(
    connection: &Connection,
) -> Result<Vec<(ProjectId, Option<i64>)>, StoreError> {
    collect(
        connection,
        &format!("SELECT id, rank FROM projects WHERE deleted = 0 ORDER BY {PROJECT_ORDER}"),
        [],
        |row| {
            let id = Uuid::from_bytes(row.get(0)?);
            Ok((ProjectId::from_uuid(id), row.get(1)?))
        },
    )
}

pub(crate) fn every_project(connection: &Connection) -> Result<Vec<Project>, StoreError> {
    collect(
        connection,
        "SELECT record FROM projects ORDER BY id",
        [],
        |row| Ok(record::<StoredProject>(row)?.to_project()?),
    )
}

pub(crate) fn project(
    connection: &Connection,
    project: ProjectId,
) -> Result<Option<Project>, StoreError> {
    first(
        connection,
        "SELECT record FROM projects WHERE id = ?1 AND deleted = 0",
        params![key(project.uuid())],
        |row| Ok(record::<StoredProject>(row)?.to_project()?),
    )
}

pub(crate) fn tasks(connection: &Connection) -> Result<Vec<TaskSummary>, StoreError> {
    collect(
        connection,
        "SELECT record, title, archived, created, last_activity, pinned, place,
                conversation_started, owner IS NOT NULL FROM tasks
         ORDER BY last_activity DESC, id",
        [],
        task_summary,
    )
}

pub(crate) fn task(
    connection: &Connection,
    task: TaskId,
) -> Result<Option<TaskSummary>, StoreError> {
    let mut statement = connection.prepare_cached(
        "SELECT record, title, archived, created, last_activity, pinned, place,
                conversation_started, owner IS NOT NULL FROM tasks
         WHERE id = ?1",
    )?;
    let mut rows = statement.query(params![key(task.uuid())])?;
    rows.next()?.map(task_summary).transpose()
}

pub(crate) fn deleted_tasks(connection: &Connection) -> Result<Vec<DeletedTask>, StoreError> {
    collect(
        connection,
        "SELECT record, title, created, last_activity, deleted, owner IS NOT NULL FROM deleted_tasks
         ORDER BY deleted DESC, id",
        [],
        |row| {
            let stored: StoredTask = record(row)?;
            Ok(DeletedTask {
                task: stored.to_task()?,
                title: title(row)?,
                created: hlc(row.get(2)?)?,
                last_activity: hlc(row.get(3)?)?,
                deleted: hlc(row.get(4)?)?,
                shared_with_this_account: row.get(5)?,
            })
        },
    )
}

/// The title in column 1 of `row`, if it has one.
fn title(row: &Row<'_>) -> Result<Option<Name>, StoreError> {
    row.get::<_, Option<String>>(1)?
        .map(|title| {
            Name::new(title).map_err(|error| StoreError::Corrupt {
                reason: error.to_string(),
            })
        })
        .transpose()
}

fn task_summary(row: &Row<'_>) -> Result<TaskSummary, StoreError> {
    let stored: StoredTask = record(row)?;
    let title = title(row)?;
    Ok(TaskSummary {
        task: stored.to_task()?,
        title,
        archived: row.get(2)?,
        created: hlc(row.get(3)?)?,
        last_activity: hlc(row.get(4)?)?,
        pinned: row.get(5)?,
        place: row.get(6)?,
        conversation_started: row.get(7)?,
        shared_with_this_account: row.get(8)?,
    })
}

/// The order Automations are listed in: the ones the user placed by rank,
/// then the rest by name.
const AUTOMATION_ORDER: &str = "rank IS NULL, rank, name COLLATE NOCASE, id";

pub(crate) fn automations(connection: &Connection) -> Result<Vec<Automation>, StoreError> {
    collect(
        connection,
        &format!("SELECT record FROM automations ORDER BY {AUTOMATION_ORDER}"),
        [],
        |row| Ok(record::<StoredAutomation>(row)?.to_automation()?),
    )
}

pub(crate) fn automation_ranks(
    connection: &Connection,
) -> Result<Vec<(AutomationId, Option<i64>)>, StoreError> {
    collect(
        connection,
        &format!("SELECT id, rank FROM automations ORDER BY {AUTOMATION_ORDER}"),
        [],
        |row| {
            let id = Uuid::from_bytes(row.get(0)?);
            Ok((AutomationId::from_uuid(id), row.get(1)?))
        },
    )
}

pub(crate) fn automation(
    connection: &Connection,
    automation: AutomationId,
) -> Result<Option<Automation>, StoreError> {
    first(
        connection,
        "SELECT record FROM automations WHERE id = ?1",
        params![key(automation.uuid())],
        |row| Ok(record::<StoredAutomation>(row)?.to_automation()?),
    )
}

/// A Concierge Skill as the store keeps it (ADR 0090).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillEntry {
    /// The Skill.
    pub skill: Skill,
    /// Whether new Tasks get it.
    pub enabled: bool,
}

const SKILL_COLUMNS: &str = "SELECT text, enabled FROM skills";

fn skill_entry(row: &Row<'_>) -> Result<SkillEntry, StoreError> {
    let skill = Skill::parse(row.get::<_, String>(0)?).map_err(|error| StoreError::Corrupt {
        reason: error.to_string(),
    })?;
    Ok(SkillEntry {
        skill,
        enabled: row.get(1)?,
    })
}

pub(crate) fn skills(connection: &Connection) -> Result<Vec<SkillEntry>, StoreError> {
    collect(
        connection,
        &format!("{SKILL_COLUMNS} ORDER BY name"),
        [],
        skill_entry,
    )
}

pub(crate) fn skill(
    connection: &Connection,
    name: &SkillName,
) -> Result<Option<SkillEntry>, StoreError> {
    first(
        connection,
        &format!("{SKILL_COLUMNS} WHERE name = ?1"),
        params![name.as_str()],
        skill_entry,
    )
}

pub(crate) fn run_of_task(
    connection: &Connection,
    task: TaskId,
) -> Result<Option<Run>, StoreError> {
    first(
        connection,
        "SELECT record FROM runs WHERE task = ?1",
        params![key(task.uuid())],
        |row| Ok(record::<StoredRun>(row)?.to_run()),
    )
}

pub(crate) fn unfinished_runs(
    connection: &Connection,
    machine: MachineId,
) -> Result<Vec<Run>, StoreError> {
    collect(
        connection,
        "SELECT record FROM runs WHERE outcome IS NULL AND machine = ?1 ORDER BY started, id",
        params![key(machine.uuid())],
        |row| Ok(record::<StoredRun>(row)?.to_run()),
    )
}

pub(crate) fn newest_run_on(
    connection: &Connection,
    automation: AutomationId,
    machine: MachineId,
) -> Result<Option<Run>, StoreError> {
    first(
        connection,
        "SELECT record FROM runs WHERE automation = ?1 AND machine = ?2
         ORDER BY started DESC, id LIMIT 1",
        params![key(automation.uuid()), key(machine.uuid())],
        |row| Ok(record::<StoredRun>(row)?.to_run()),
    )
}

/// What `run_history` and `run_summary_of_task` select, so both read a row
/// the same way. Whether the Task is gone comes from the `tasks` table at
/// query time (ADR 0047).
const RUN_SUMMARY: &str = "SELECT record, started, outcome,
     NOT EXISTS (SELECT 1 FROM tasks WHERE tasks.id = runs.task) FROM runs";

fn run_summary(row: &Row<'_>) -> Result<RunSummary, StoreError> {
    let outcome = row
        .get::<_, Option<String>>(2)?
        .map(|spelled| StoredRunOutcome::from_spelled(&spelled))
        .transpose()?;
    Ok(RunSummary {
        run: record::<StoredRun>(row)?.to_run(),
        started: hlc(row.get(1)?)?,
        outcome,
        task_deleted: row.get(3)?,
    })
}

pub(crate) fn run_history(
    connection: &Connection,
    automation: AutomationId,
    limit: usize,
) -> Result<Vec<RunSummary>, StoreError> {
    let limit = i64::try_from(limit.min(MAX_PAGE)).unwrap_or(i64::MAX);
    collect(
        connection,
        &format!("{RUN_SUMMARY} WHERE automation = ?1 ORDER BY started DESC, id LIMIT ?2"),
        params![key(automation.uuid()), limit],
        run_summary,
    )
}

pub(crate) fn run_summary_of_task(
    connection: &Connection,
    task: TaskId,
) -> Result<Option<RunSummary>, StoreError> {
    first(
        connection,
        &format!("{RUN_SUMMARY} WHERE task = ?1"),
        params![key(task.uuid())],
        run_summary,
    )
}

pub(crate) fn outputs(connection: &Connection, task: TaskId) -> Result<Vec<Output>, StoreError> {
    collect(
        connection,
        "SELECT path, change FROM outputs WHERE task = ?1 ORDER BY path",
        params![key(task.uuid())],
        output,
    )
}

pub(crate) fn outputs_with_machines(
    connection: &Connection,
    task: TaskId,
) -> Result<Vec<RecordedOutput>, StoreError> {
    collect(
        connection,
        "SELECT path, change, machine FROM outputs WHERE task = ?1 ORDER BY path",
        params![key(task.uuid())],
        |row| {
            let machine: Option<Vec<u8>> = row.get(2)?;
            let machine = machine.ok_or_else(|| StoreError::Corrupt {
                reason: "an Output no Machine recorded".to_owned(),
            })?;
            Ok(RecordedOutput {
                output: output(row)?,
                machine: MachineId::from_uuid(uuid(&machine)?),
            })
        },
    )
}

/// The Output in columns 0 (path) and 1 (change) of `row`.
fn output(row: &Row<'_>) -> Result<Output, StoreError> {
    let change = StoredOutputChange::from_spelled(&row.get::<_, String>(1)?)?;
    Output::new(row.get::<_, String>(0)?, change.to_change()).map_err(|error| StoreError::Corrupt {
        reason: error.to_string(),
    })
}

pub(crate) fn history(
    connection: &Connection,
    task: TaskId,
    before: Option<Cursor>,
    limit: usize,
) -> Result<HistoryPage, StoreError> {
    // One read transaction, so the other Accounts' Machines and the events
    // come from one snapshot: an ingest between them can't let another
    // Account's own event into the page.
    let snapshot = connection.unchecked_transaction()?;
    let page = history_page(&snapshot, task, before, limit)?;
    snapshot.commit()?;
    Ok(page)
}

fn history_page(
    connection: &Connection,
    task: TaskId,
    before: Option<Cursor>,
    limit: usize,
) -> Result<HistoryPage, StoreError> {
    let limit = limit.clamp(1, MAX_PAGE);
    // One row past the page says whether an older page exists.
    let fetch = i64::try_from(limit + 1).unwrap_or(i64::MAX);
    let page_task = task.uuid();
    let task = key(page_task);
    let mut statement;
    let mut rows = if let Some(before) = before {
        statement = connection.prepare_cached(
            "SELECT machine, sequence, hlc, payload FROM events
             WHERE task = ?1 AND (hlc, machine, sequence) < (?2, ?3, ?4)
             ORDER BY hlc DESC, machine DESC, sequence DESC LIMIT ?5",
        )?;
        statement.query(params![
            task,
            before.at.to_packed(),
            key(before.id.machine.uuid()),
            sequence_to_sql(before.id.sequence),
            fetch
        ])?
    } else {
        statement = connection.prepare_cached(
            "SELECT machine, sequence, hlc, payload FROM events WHERE task = ?1
             ORDER BY hlc DESC, machine DESC, sequence DESC LIMIT ?2",
        )?;
        statement.query(params![task, fetch])?
    };

    let others = crate::sharing::other_machines(connection)?
        .into_iter()
        .map(|(machine, _)| machine)
        .collect::<std::collections::HashSet<_>>();
    let mut entries = Vec::new();
    let mut read = 0;
    let mut last = None;
    while let Some(row) = rows.next()? {
        if read == limit {
            return Ok(HistoryPage {
                entries,
                older: last,
            });
        }
        read += 1;
        let (cursor, entry) = history_row(row, &others, page_task)?;
        last = Some(cursor);
        entries.extend(entry);
    }
    Ok(HistoryPage {
        entries,
        older: None,
    })
}

/// The cursor of one `history_page` row, and what it shows in the page:
/// `None` for an event the page leaves out.
fn history_row(
    row: &Row<'_>,
    others: &std::collections::HashSet<MachineId>,
    page_task: Uuid,
) -> Result<(Cursor, Option<Recorded>), StoreError> {
    let id = event_id(&row.get::<_, Vec<u8>>(0)?, row.get(1)?)?;
    let at = hlc(row.get(2)?)?;
    let cursor = Cursor { at, id };
    // An event this version can't read, such as one from a newer
    // Concierge, still takes its place in the paging, but there is
    // nothing to show for it (ADR 0011).
    let stored = from_json(&row.get::<_, String>(3)?).unwrap_or(StoredEvent::Unknown);
    // What another Account sets for itself in a shared Task is its
    // own, and isn't this Account's history (ADR 0086).
    let decoded = stored.to_event();
    // Nor is an event it stored under this Task that is about another,
    // which replay and ingest leave out too.
    if others.contains(&id.machine)
        && (!crate::sharing::belongs_to_the_task(&stored)
            || matches!(&decoded, Ok(Some(event))
                if crate::projection::strays(event, Some(page_task))))
    {
        return Ok((cursor, None));
    }
    let entry = match decoded {
        Ok(Some(event)) => Some(Recorded { id, at, event }),
        _ => None,
    };
    Ok((cursor, entry))
}

pub(crate) fn access_before(
    connection: &Connection,
    task: TaskId,
    before: Cursor,
) -> Result<Option<Access>, StoreError> {
    last_before(
        connection,
        task,
        before,
        ["created", "access_changed"],
        TaskEvent::access,
    )
}

pub(crate) fn connectors_before(
    connection: &Connection,
    task: TaskId,
    before: Cursor,
) -> Result<Option<ConnectorChoices>, StoreError> {
    last_before(
        connection,
        task,
        before,
        ["connectors_changed", "connectors_changed"],
        |event| match event {
            TaskEvent::ConnectorsChanged { choices, .. } => Some(choices.clone()),
            _ => None,
        },
    )
}

/// What `pick` takes from the last of `task`'s events of the `kinds`
/// before `before`.
fn last_before<T>(
    connection: &Connection,
    task: TaskId,
    before: Cursor,
    kinds: [&str; 2],
    pick: impl Fn(&TaskEvent) -> Option<T>,
) -> Result<Option<T>, StoreError> {
    // Only those events are read back, picked out by the tags `StoredEvent`
    // writes. A payload that isn't JSON is passed over, as history passes
    // over an event it can't read.
    let mut statement = connection.prepare_cached(
        "SELECT payload FROM events
         WHERE task = ?1 AND (hlc, machine, sequence) < (?2, ?3, ?4)
           AND machine NOT IN (SELECT machine FROM machine_accounts)
           AND CASE WHEN json_valid(payload)
               THEN json_extract(payload, '$.group') = 'task'
                    AND json_extract(payload, '$.kind') IN (?5, ?6)
               ELSE 0 END
         ORDER BY hlc DESC, machine DESC, sequence DESC",
    )?;
    let mut rows = statement.query(params![
        key(task.uuid()),
        before.at.to_packed(),
        key(before.id.machine.uuid()),
        sequence_to_sql(before.id.sequence),
        kinds[0],
        kinds[1],
    ])?;
    while let Some(row) = rows.next()? {
        let stored = from_json(&row.get::<_, String>(0)?).unwrap_or(StoredEvent::Unknown);
        if let Ok(Some(Event::Task(event))) = stored.to_event()
            && let Some(found) = pick(&event)
        {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

pub(crate) fn allowed_for_task(
    connection: &Connection,
    task: TaskId,
) -> Result<BTreeSet<String>, StoreError> {
    // Picked out by the tags `StoredEvent` writes, as in `access_before`.
    let mut statement = connection.prepare_cached(
        "SELECT payload FROM events
         WHERE task = ?1
           AND machine NOT IN (SELECT machine FROM machine_accounts)
           AND CASE WHEN json_valid(payload)
               THEN json_extract(payload, '$.group') = 'activity'
                    AND json_extract(payload, '$.kind') = 'permission_asked'
                    AND json_extract(payload, '$.outcome') = 'allowed_for_task'
               ELSE 0 END",
    )?;
    let mut rows = statement.query(params![key(task.uuid())])?;
    let mut allowed = BTreeSet::new();
    while let Some(row) = rows.next()? {
        let stored = from_json(&row.get::<_, String>(0)?).unwrap_or(StoredEvent::Unknown);
        if let Ok(Some(Event::Activity(TaskActivity::PermissionAsked {
            deleter: Some(deleter),
            outcome: PermissionOutcome::AllowedForTask,
            ..
        }))) = stored.to_event()
        {
            allowed.insert(deleter);
        }
    }
    Ok(allowed)
}

/// How many times an agent of `task`'s agent was set to work, on any Machine: a
/// follow-up to one that had ended counts again. Reads it over `connection` and
/// returns the count.
///
/// # Errors
///
/// [`StoreError::Database`].
pub(crate) fn agents_started(connection: &Connection, task: TaskId) -> Result<u32, StoreError> {
    let count = connection
        .prepare_cached(
            "SELECT count(*) FROM events
             WHERE task = ?1
               AND CASE WHEN json_valid(payload)
                   THEN json_extract(payload, '$.group') = 'activity'
                        AND json_extract(payload, '$.kind') = 'agent_started'
                   ELSE 0 END",
        )?
        .query_row(params![key(task.uuid())], |row| row.get(0))?;
    Ok(count)
}

pub(crate) fn search(
    connection: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<SearchHit>, StoreError> {
    let Some(expression) = match_expression(query) else {
        return Ok(Vec::new());
    };
    let limit = i64::try_from(limit.clamp(1, MAX_PAGE)).unwrap_or(i64::MAX);
    // Scoring every match of a word that is in half the history is what
    // makes a search slow, so only the most recent matches are ranked. The
    // inner query finds where they start; FTS5 walks rowids, which follow
    // arrival order, without scoring anything.
    let mut statement = connection.prepare_cached(
        "SELECT events.task, events.machine, events.sequence, events.hlc,
                snippet(search, 0, char(2), char(3), '…', 16)
         FROM search JOIN events ON events.position = search.rowid
         WHERE search MATCH ?1
           AND search.rowid >= coalesce(
               (SELECT rowid FROM search WHERE search MATCH ?1
                ORDER BY rowid DESC LIMIT 1 OFFSET ?3),
               0)
         ORDER BY rank, search.rowid DESC LIMIT ?2",
    )?;
    let mut rows = statement.query(params![expression, limit, RANKED_MATCHES - 1])?;
    let mut hits = Vec::new();
    while let Some(row) = rows.next()? {
        let task: Option<Vec<u8>> = row.get(0)?;
        let task = task.ok_or_else(|| StoreError::Corrupt {
            reason: "a searchable event has no Task".to_owned(),
        })?;
        hits.push(SearchHit {
            task: TaskId::from_uuid(uuid(&task)?),
            event: event_id(&row.get::<_, Vec<u8>>(1)?, row.get(2)?)?,
            at: hlc(row.get(3)?)?,
            snippet: snippet_parts(&row.get::<_, String>(4)?),
        });
    }
    Ok(hits)
}

/// The FTS5 query for what the user typed: every word must appear, and the
/// last one may be the start of a longer word, so results show up while the
/// user is still typing. Each word is quoted, so nothing the user types is
/// read as FTS5 syntax. `None` when there is nothing to search for.
fn match_expression(query: &str) -> Option<String> {
    let words: Vec<&str> = query
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .collect();
    let (last, rest) = words.split_last()?;
    let quote = |word: &str| format!("\"{}\"", word.replace('"', "\"\""));
    Some(
        rest.iter()
            .map(|word| quote(word))
            .chain([format!("{}*", quote(last))])
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn snippet_parts(snippet: &str) -> Vec<SnippetPart> {
    let mut pieces = snippet.split(MATCH_START);
    let before = pieces.next().unwrap_or_default();
    let rest = pieces.flat_map(|piece| match piece.split_once(MATCH_END) {
        Some((matched, after)) => [
            Some(SnippetPart::Match(matched.to_owned())),
            Some(SnippetPart::Text(after.to_owned())),
        ],
        None => [Some(SnippetPart::Match(piece.to_owned())), None],
    });
    std::iter::once(SnippetPart::Text(before.to_owned()))
        .chain(rest.flatten())
        .filter(|part| !matches!(part, SnippetPart::Text(text) if text.is_empty()))
        .collect()
}

fn uuid(bytes: &[u8]) -> Result<Uuid, StoreError> {
    Uuid::from_slice(bytes).map_err(|error| StoreError::Corrupt {
        reason: error.to_string(),
    })
}

fn event_id(machine: &[u8], sequence: i64) -> Result<EventId, StoreError> {
    Ok(EventId {
        machine: MachineId::from_uuid(uuid(machine)?),
        sequence: u64::try_from(sequence).map_err(|_| StoreError::Corrupt {
            reason: format!("negative sequence number {sequence}"),
        })?,
    })
}

/// A sequence number as SQLite stores it. Numbers past `i64::MAX` can't
/// have been written, so they clamp to the largest one.
pub(crate) fn sequence_to_sql(sequence: u64) -> i64 {
    i64::try_from(sequence).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::{SnippetPart, match_expression, snippet_parts};

    #[test]
    fn every_word_is_quoted_and_the_last_may_be_a_prefix() {
        assert_eq!(
            match_expression("quarterly rep").as_deref(),
            Some(r#""quarterly" "rep"*"#)
        );
    }

    #[test]
    fn fts_syntax_in_the_query_is_taken_literally() {
        assert_eq!(
            match_expression(r#"NOT a"b OR"#).as_deref(),
            Some(r#""NOT" "a""b" "OR"*"#)
        );
    }

    #[test]
    fn a_snippet_splits_into_text_and_matches() {
        let parts = snippet_parts("…the \u{2}quarterly\u{3} report for \u{2}Q3\u{3}");

        assert_eq!(
            parts,
            vec![
                SnippetPart::Text("…the ".to_owned()),
                SnippetPart::Match("quarterly".to_owned()),
                SnippetPart::Text(" report for ".to_owned()),
                SnippetPart::Match("Q3".to_owned()),
            ]
        );
    }
}
