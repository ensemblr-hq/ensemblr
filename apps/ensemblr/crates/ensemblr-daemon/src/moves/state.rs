//! A Workspace's events and local rows, taken out of the source's store and
//! put in the target's (ADR 0194, §4). `state.json` in the package. Part C2.

use ensemblr_core::bundle::BundleRecord;
use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::{SessionId, Workspace, WorkspaceId};
use ensemblr_event::{EventId, Hlc, Recorded, Subject};
use ensemblr_log::{Continuity, Write};
use ensemblr_protocol::MoveFailure;
use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{Connection, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::ledger::store_failed;
use crate::plans::approval::{self, Approval};
use crate::shared::Shared;
use crate::store::{Store, StoreError};

/// Everything of a Workspace that moves besides its files: its Subject's
/// events and the local rows of the tables that travel.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MovedState {
    /// Every event of the Workspace's Subject, in log order, unchanged.
    pub(crate) events: Vec<MovedEvent>,
    /// The local rows.
    pub(crate) rows: LocalRows,
    /// The Workspace's Sessions: the rows of a table keyed by Session are
    /// the target's to replace for exactly these, and no others.
    #[serde(default)]
    pub(crate) sessions: Vec<SessionId>,
    /// The part of the Workspace bundle `Apply` takes in. The source's
    /// `Prepare` sets it from the bundle it wrote, before `state.json` is
    /// packed.
    #[serde(default)]
    pub(crate) bundle: Option<BundleRecord>,
}

/// One event as the package carries it: the log's id, clock and payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MovedEvent {
    /// The Machine that wrote it, as its id's text.
    pub(crate) machine: String,
    /// Its number among that Machine's events.
    pub(crate) sequence: u64,
    /// Its clock, packed (`Hlc::to_packed`).
    pub(crate) at: i64,
    /// The JSON exactly as first written.
    pub(crate) payload: String,
}

/// The rows of the tables that travel, one JSON object per row, one array
/// per table, and the Sessions' approved plans not yet implemented.
/// `workspace_places`, `setup_marks`, `terminals`, `archives`,
/// `session_links`, `pr_snapshots`, `github_threads` and `control_ledger`
/// stay behind.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LocalRows {
    /// `timeline` of the Workspace's Sessions.
    pub(crate) timeline: Vec<Value>,
    /// `branch_points`.
    pub(crate) branch_points: Vec<Value>,
    /// `session_allowances`.
    pub(crate) session_allowances: Vec<Value>,
    /// `session_connectors`.
    pub(crate) session_connectors: Vec<Value>,
    /// `queued_messages` with `parked = 1`.
    pub(crate) queued_messages: Vec<Value>,
    /// `comment_positions` of the Workspace.
    pub(crate) comment_positions: Vec<Value>,
    /// The approvals `local_settings` keeps for the Sessions, each waiting
    /// for the turn that implements its plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) plan_approvals: Vec<(SessionId, Approval)>,
}

/// What one table keeps of a Workspace: the columns that travel and the
/// column that says whose a row is. Fixed here, so a package never names
/// a table or a column.
struct Table {
    name: &'static str,
    columns: &'static [&'static str],
    /// The column holding a Session's id or the Workspace's.
    by: &'static str,
    /// Whether `by` holds a Session's id, else the Workspace's.
    per_session: bool,
    /// Which rows travel, as SQL.
    only: Option<&'static str>,
}

const TIMELINE: Table = Table {
    name: "timeline",
    columns: &[
        "session",
        "seq",
        "turn",
        "kind",
        "parent_call",
        "harness_ref",
        "body",
        "at",
    ],
    by: "session",
    per_session: true,
    only: None,
};
const BRANCH_POINTS: Table = Table {
    name: "branch_points",
    columns: &["session", "seq", "point"],
    by: "session",
    per_session: true,
    only: None,
};
const ALLOWANCES: Table = Table {
    name: "session_allowances",
    columns: &["session", "key"],
    by: "session",
    per_session: true,
    only: None,
};
const CONNECTORS: Table = Table {
    name: "session_connectors",
    columns: &["session", "server", "setting"],
    by: "session",
    per_session: true,
    only: None,
};
const QUEUED: Table = Table {
    name: "queued_messages",
    columns: &["session", "position", "text", "parked", "message"],
    by: "session",
    per_session: true,
    only: Some("parked = 1"),
};
const COMMENTS: Table = Table {
    name: "comment_positions",
    columns: &["comment", "workspace", "content", "line", "placement"],
    by: "workspace",
    per_session: false,
    only: None,
};

/// The source's events and rows for `workspace`. Part C1 calls it.
///
/// # Errors
///
/// `MoveFailure::NotLive` for a Workspace the daemon doesn't hold,
/// `MoveFailure::Failed` when the store does.
pub(crate) fn export(shared: &Shared, workspace: WorkspaceId) -> Result<MovedState, MoveFailure> {
    let sessions: Vec<SessionId> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .ok_or(MoveFailure::NotLive)?
        .workspace
        .sessions
        .keys()
        .copied()
        .collect();
    export_from(&shared.state.store(), workspace, sessions).map_err(|error| store_failed(&error))
}

/// [`export`] from `store`, for `sessions` of `workspace`.
fn export_from(
    store: &Store,
    workspace: WorkspaceId,
    sessions: Vec<SessionId>,
) -> Result<MovedState, StoreError> {
    let subject = Subject {
        kind: events::WORKSPACE,
        id: workspace.uuid(),
    };
    let events = store
        .subject_events(subject)?
        .into_iter()
        .map(|event| MovedEvent {
            machine: event.id.machine.uuid().to_string(),
            sequence: event.id.sequence,
            at: event.at.to_packed(),
            payload: event.payload,
        })
        .collect();
    let rows = store.read(|connection| {
        let ids = Ids::of(workspace, &sessions);
        Ok(LocalRows {
            timeline: export_table(connection, &TIMELINE, &ids)?,
            branch_points: export_table(connection, &BRANCH_POINTS, &ids)?,
            session_allowances: export_table(connection, &ALLOWANCES, &ids)?,
            session_connectors: export_table(connection, &CONNECTORS, &ids)?,
            queued_messages: export_table(connection, &QUEUED, &ids)?,
            comment_positions: export_table(connection, &COMMENTS, &ids)?,
            plan_approvals: approval::of(connection, &sessions)?,
        })
    })?;
    Ok(MovedState {
        events,
        rows,
        sessions,
        bundle: None,
    })
}

/// Whose rows a Move carries, as the text the tables keep.
struct Ids {
    workspace: String,
    sessions: Vec<String>,
}

impl Ids {
    fn of(workspace: WorkspaceId, sessions: &[SessionId]) -> Self {
        Self {
            workspace: workspace.to_string(),
            sessions: sessions.iter().map(ToString::to_string).collect(),
        }
    }

    fn of_table(&self, table: &Table) -> &[String] {
        if table.per_session {
            &self.sessions
        } else {
            std::slice::from_ref(&self.workspace)
        }
    }
}

/// `table`'s rows of whoever `ids` names, as JSON objects.
fn export_table(
    connection: &Connection,
    table: &Table,
    ids: &Ids,
) -> Result<Vec<Value>, StoreError> {
    let filter = table
        .only
        .map_or_else(String::new, |only| format!(" AND {only}"));
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {} FROM {} WHERE {} = ?1{filter}",
        table.columns.join(", "),
        table.name,
        table.by
    ))?;
    let mut out = Vec::new();
    for id in ids.of_table(table) {
        let mut rows = statement.query([id])?;
        while let Some(row) = rows.next()? {
            let mut object = serde_json::Map::new();
            for (index, column) in table.columns.iter().enumerate() {
                object.insert((*column).to_owned(), to_json(row.get_ref(index)?));
            }
            out.push(Value::Object(object));
        }
    }
    Ok(out)
}

fn to_json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Integer(number) => Value::from(number),
        ValueRef::Real(number) => {
            serde_json::Number::from_f64(number).map_or(Value::Null, Value::Number)
        }
        ValueRef::Text(text) => Value::String(String::from_utf8_lossy(text).into_owned()),
        ValueRef::Null | ValueRef::Blob(_) => Value::Null,
    }
}

fn to_sql(value: Option<&Value>) -> Result<Sql, StoreError> {
    match value {
        None | Some(Value::Null) => Ok(Sql::Null),
        Some(Value::Bool(flag)) => Ok(Sql::Integer(i64::from(*flag))),
        Some(Value::Number(number)) => number
            .as_i64()
            .map(Sql::Integer)
            .or_else(|| number.as_f64().map(Sql::Real))
            .ok_or_else(|| refused("a number out of range")),
        Some(Value::String(text)) => Ok(Sql::Text(text.clone())),
        Some(_) => Err(refused("a row holds a value that isn't a column's")),
    }
}

fn refused(what: &str) -> StoreError {
    StoreError::Encode(format!("state.json: {what}"))
}

/// Puts `state` in the target's log and store inside `write`'s transaction: the
/// events as another Machine's (they reach this log with gaps, since a Move sends
/// one Subject), the rows in place of the target's own for these Sessions, then
/// `arrived` as the target's own, so it sorts after everything and the fold takes
/// its Project. `workspace` names the Subject the events are written under and
/// scopes the rows.
///
/// # Errors
///
/// A `StoreError` when the log, a table or a row of the package refuses.
pub(crate) fn import(
    write: &mut Write<'_>,
    workspace: WorkspaceId,
    state: &MovedState,
    arrived: &WorkspaceEvent,
) -> Result<(), StoreError> {
    let subject = Subject {
        kind: events::WORKSPACE,
        id: workspace.uuid(),
    };
    for event in &state.events {
        write.insert(&recorded(event, subject)?, Continuity::Gaps)?;
    }
    let ids = Ids::of(workspace, &state.sessions);
    let rows = &state.rows;
    for (table, rows) in [
        (&TIMELINE, &rows.timeline),
        (&BRANCH_POINTS, &rows.branch_points),
        (&ALLOWANCES, &rows.session_allowances),
        (&CONNECTORS, &rows.session_connectors),
        (&QUEUED, &rows.queued_messages),
        (&COMMENTS, &rows.comment_positions),
    ] {
        import_table(write.sql(), table, &ids, rows)?;
    }
    approval::replace(write.sql(), &state.sessions, &rows.plan_approvals)?;
    let payload = ensemblr_event::to_json(arrived).map_err(|error| StoreError::Encode(error.0))?;
    write.append(Some(subject), &payload)?;
    Ok(())
}

/// Whether `state` names rows that aren't `workspace`'s own here: a Session
/// its `folded` events don't hold, or another Workspace here holds, or a
/// comment another Workspace's position here keys. [`import`] replaces the
/// rows of whoever `state` names, so `Apply` refuses such a package before
/// anything is made (ADR 0194).
///
/// # Errors
///
/// `MoveFailure::Failed` when the store does.
pub(crate) fn names_foreign_rows(
    shared: &Shared,
    workspace: WorkspaceId,
    folded: &Workspace,
    state: &MovedState,
) -> Result<bool, MoveFailure> {
    let foreign_session = {
        let records = shared.state.records();
        state.sessions.iter().any(|session| {
            !folded.sessions.contains_key(session)
                || records.workspaces.values().any(|entry| {
                    entry.workspace.id != workspace
                        && entry.workspace.sessions.contains_key(session)
                })
        })
    };
    if foreign_session {
        return Ok(true);
    }
    shared
        .state
        .store()
        .read(|connection| foreign_comments(connection, workspace, &state.rows.comment_positions))
        .map_err(|error| store_failed(&error))
}

/// Whether a row of `rows` keys a comment another Workspace's position here
/// holds, or names none.
fn foreign_comments(
    connection: &Connection,
    workspace: WorkspaceId,
    rows: &[Value],
) -> Result<bool, StoreError> {
    let mut held = connection
        .prepare_cached("SELECT 1 FROM comment_positions WHERE comment = ?1 AND workspace != ?2")?;
    let workspace = workspace.to_string();
    for row in rows {
        let Some(comment) = row.get("comment").and_then(Value::as_str) else {
            return Ok(true);
        };
        if held.exists([comment, workspace.as_str()])? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn recorded(event: &MovedEvent, subject: Subject) -> Result<Recorded<String>, StoreError> {
    let machine = uuid::Uuid::parse_str(&event.machine)
        .map(ensemblr_base::MachineId::from_uuid)
        .map_err(|_| refused("an event names a Machine that isn't an id"))?;
    let at = Hlc::from_packed(event.at).ok_or_else(|| refused("an event has a negative clock"))?;
    Ok(Recorded {
        id: EventId {
            machine,
            sequence: event.sequence,
        },
        at,
        subject: Some(subject),
        payload: event.payload.clone(),
    })
}

/// Replaces `table`'s rows of whoever `ids` names with `rows`, refusing a
/// row that is somebody else's.
fn import_table(
    sql: &Transaction<'_>,
    table: &Table,
    ids: &Ids,
    rows: &[Value],
) -> Result<(), StoreError> {
    let owners = ids.of_table(table);
    for owner in owners {
        sql.execute(
            &format!("DELETE FROM {} WHERE {} = ?1", table.name, table.by),
            [owner],
        )?;
    }
    let marks = (1..=table.columns.len())
        .map(|number| format!("?{number}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut insert = sql.prepare_cached(&format!(
        "INSERT OR REPLACE INTO {} ({}) VALUES ({marks})",
        table.name,
        table.columns.join(", ")
    ))?;
    for row in rows {
        let object = row
            .as_object()
            .ok_or_else(|| refused("a row isn't an object"))?;
        let owner = object.get(table.by).and_then(Value::as_str);
        if !owner.is_some_and(|owner| owners.iter().any(|known| known == owner)) {
            return Err(refused("a row belongs to someone this Move doesn't carry"));
        }
        let values = table
            .columns
            .iter()
            .map(|column| to_sql(object.get(*column)))
            .collect::<Result<Vec<_>, _>>()?;
        insert.execute(rusqlite::params_from_iter(values))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::events::fold_workspace;
    use ensemblr_core::{
        BoardColumn, BranchName, EnvironmentId, Lifecycle, MoveId, NameState, Ownership, ProjectId,
        Source, WorkspaceName,
    };

    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
        (directory, store)
    }

    fn created(project: ProjectId) -> WorkspaceEvent {
        let branch = BranchName::new("feature").unwrap();
        WorkspaceEvent::Created {
            pickup: None,
            project,
            name: WorkspaceName::new("Moving").unwrap(),
            naming: NameState::default(),
            branch: branch.clone(),
            ownership: Ownership::Cut,
            base: None,
            source: Source::Branch {
                name: branch,
                duplicate: false,
            },
            column: BoardColumn::default(),
            issues: Vec::new(),
        }
    }

    fn arrived(project: ProjectId) -> WorkspaceEvent {
        WorkspaceEvent::Arrived {
            project,
            from: EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
            mv: MoveId::from_uuid(uuid::Uuid::now_v7()),
        }
    }

    fn folded(store: &Store, workspace: WorkspaceId) -> Option<Workspace> {
        let subject = Subject {
            kind: events::WORKSPACE,
            id: workspace.uuid(),
        };
        store
            .subject_events(subject)
            .unwrap()
            .iter()
            .fold(None, |state, event| {
                let read = ensemblr_event::from_json::<WorkspaceEvent>(&event.payload).unwrap();
                fold_workspace(state, workspace, &read)
            })
    }

    fn seed(store: &mut Store, workspace: WorkspaceId, session: SessionId, project: ProjectId) {
        store
            .record(events::WORKSPACE, workspace.uuid(), &created(project), |sql| {
                let (ws, se) = (workspace.to_string(), session.to_string());
                sql.execute(
                    "INSERT INTO timeline (session, seq, turn, kind, parent_call, harness_ref, body, at)
                     VALUES (?1, 1, 1, 'user', NULL, NULL, '{}', 5)",
                    [&se],
                )?;
                sql.execute(
                    "INSERT INTO branch_points (session, seq, point) VALUES (?1, 1, 'p')",
                    [&se],
                )?;
                sql.execute(
                    "INSERT INTO session_allowances (session, key) VALUES (?1, 'k')",
                    [&se],
                )?;
                sql.execute(
                    "INSERT INTO session_connectors (session, server, setting) VALUES (?1, 's', 'off')",
                    [&se],
                )?;
                sql.execute(
                    "INSERT INTO queued_messages (session, position, text, parked) VALUES (?1, 0, 'parked', 1)",
                    [&se],
                )?;
                sql.execute(
                    "INSERT INTO queued_messages (session, position, text, parked) VALUES (?1, 1, 'loose', 0)",
                    [&se],
                )?;
                sql.execute(
                    "INSERT INTO comment_positions (comment, workspace, content, line, placement)
                     VALUES ('c1', ?1, 'x', 3, 'p')",
                    [&ws],
                )?;
                // Another Workspace's rows must stay behind.
                sql.execute(
                    "INSERT INTO comment_positions (comment, workspace, content, placement)
                     VALUES ('c2', 'other', 'x', 'p')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn rows_of(store: &Store, table: &str) -> i64 {
        store
            .read(|connection| {
                Ok(
                    connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                        row.get(0)
                    })?,
                )
            })
            .unwrap()
    }

    #[test]
    fn a_package_naming_another_workspaces_comment_names_foreign_rows() {
        let (_one, mut target) = store();
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let session = SessionId::from_uuid(uuid::Uuid::now_v7());
        // `c1` is this Workspace's own here, `c2` is `other`'s.
        seed(
            &mut target,
            workspace,
            session,
            ProjectId::from_uuid(uuid::Uuid::now_v7()),
        );
        let foreign = |rows: Vec<Value>| {
            target
                .read(|connection| foreign_comments(connection, workspace, &rows))
                .unwrap()
        };
        assert!(!foreign(vec![serde_json::json!({"comment": "c1"})]));
        assert!(!foreign(vec![serde_json::json!({"comment": "new"})]));
        assert!(foreign(vec![serde_json::json!({"comment": "c2"})]));
        assert!(
            foreign(vec![serde_json::json!({"line": 3})]),
            "a row naming no comment"
        );
    }

    #[test]
    fn what_one_store_exports_another_takes_in_and_folds_the_same_with_the_targets_project() {
        let (_one, mut source) = store();
        let (_two, mut target) = store();
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let session = SessionId::from_uuid(uuid::Uuid::now_v7());
        let (theirs, ours) = (
            ProjectId::from_uuid(uuid::Uuid::now_v7()),
            ProjectId::from_uuid(uuid::Uuid::now_v7()),
        );
        seed(&mut source, workspace, session, theirs);
        let state = export_from(&source, workspace, vec![session]).unwrap();
        assert_eq!(state.events.len(), 1);
        assert_eq!(
            state.rows.queued_messages.len(),
            1,
            "only parked ones travel"
        );
        assert_eq!(
            state.rows.comment_positions.len(),
            1,
            "only this Workspace's"
        );

        target
            .write(|write| import(write, workspace, &state, &arrived(ours)))
            .unwrap();

        let (before, after) = (
            folded(&source, workspace).unwrap(),
            folded(&target, workspace).unwrap(),
        );
        assert_eq!(before.project, theirs);
        assert_eq!(after.project, ours, "the fold takes the target's Project");
        assert_eq!(after.lifecycle, Lifecycle::Live);
        assert_eq!(
            Workspace {
                project: theirs,
                ..after
            },
            before,
            "nothing else of the Workspace differs"
        );
        for (table, on_source) in [
            ("timeline", 1),
            ("branch_points", 1),
            ("session_allowances", 1),
            ("session_connectors", 1),
            ("queued_messages", 2),
            ("comment_positions", 2),
        ] {
            assert_eq!(rows_of(&source, table), on_source, "{table} on the source");
            assert_eq!(rows_of(&target, table), 1, "{table} on the target");
        }
    }

    #[test]
    fn a_move_back_folds_live_with_the_sources_project_and_replaces_its_rows() {
        let (_one, mut source) = store();
        let (_two, mut target) = store();
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let session = SessionId::from_uuid(uuid::Uuid::now_v7());
        let (theirs, ours) = (
            ProjectId::from_uuid(uuid::Uuid::now_v7()),
            ProjectId::from_uuid(uuid::Uuid::now_v7()),
        );
        seed(&mut source, workspace, session, theirs);
        let there = export_from(&source, workspace, vec![session]).unwrap();
        target
            .write(|write| import(write, workspace, &there, &arrived(ours)))
            .unwrap();
        // Work on the target, then move back to the source, which holds half
        // of the events already and a stale row of its own.
        target
            .record(
                events::WORKSPACE,
                workspace.uuid(),
                &WorkspaceEvent::PinChanged { pinned: true },
                |sql| {
                    sql.execute("UPDATE timeline SET body = 'newer'", [])?;
                    Ok(())
                },
            )
            .unwrap();
        let back = export_from(&target, workspace, vec![session]).unwrap();
        assert_eq!(back.events.len(), 3, "created, arrived, pinned");

        source
            .write(|write| import(write, workspace, &back, &arrived(theirs)))
            .unwrap();

        let result = folded(&source, workspace).unwrap();
        assert_eq!(result.project, theirs, "the last Arrived is the source's");
        assert_eq!(result.lifecycle, Lifecycle::Live);
        assert!(result.pinned, "the target's work came back");
        let body: String = source
            .read(|connection| {
                Ok(connection.query_row("SELECT body FROM timeline", [], |row| row.get(0))?)
            })
            .unwrap();
        assert_eq!(body, "newer");
        assert_eq!(rows_of(&source, "timeline"), 1);
    }

    #[test]
    fn a_row_of_someone_else_in_the_package_is_refused_and_nothing_is_kept() {
        let (_one, mut target) = store();
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let state = MovedState {
            rows: LocalRows {
                timeline: vec![serde_json::json!({
                    "session": "somebody-else", "seq": 1, "turn": 1, "kind": "user",
                    "parent_call": null, "harness_ref": null, "body": "{}", "at": 1
                })],
                ..LocalRows::default()
            },
            ..MovedState::default()
        };
        let project = ProjectId::from_uuid(uuid::Uuid::now_v7());
        let result = target.write(|write| import(write, workspace, &state, &arrived(project)));
        assert!(result.is_err());
        assert_eq!(rows_of(&target, "timeline"), 0);
        assert!(folded(&target, workspace).is_none());
    }
}
