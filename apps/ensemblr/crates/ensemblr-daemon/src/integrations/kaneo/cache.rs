//! Durable cache pages and metadata, local to this Environment.
use super::{Failure, KaneoAccountId, Shared};
use ensemblr_kaneo::model::{Column, KaneoProject, Label, Member, Task};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
/// Complete metadata needed to interpret cached REST rows.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(super) struct Tables {
    pub projects: Vec<KaneoProject>,
    pub columns: Vec<Column>,
    pub users: Vec<Member>,
    #[serde(default)]
    pub organization_users: std::collections::HashMap<String, Vec<Member>>,
    #[serde(default)]
    pub organization_labels: std::collections::HashMap<String, Vec<Label>>,
    pub labels: Vec<Label>,
    #[serde(default)]
    pub issue_labels: std::collections::HashMap<String, Vec<Label>>,
}
/// Reads `id`'s durable metadata from `shared`.
/// # Errors
/// Returns Internal for database or decoding failures.
pub(super) fn tables(shared: &Shared, id: KaneoAccountId) -> Result<Tables, Failure> {
    let data: Option<String> = shared
        .state
        .store()
        .read(|db| {
            Ok(db
                .query_row(
                    "SELECT data FROM kaneo_metadata WHERE account=?1",
                    [id.to_string()],
                    |r| r.get(0),
                )
                .optional()?)
        })
        .map_err(|_| Failure::Internal)?;
    data.map_or_else(
        || Ok(Tables::default()),
        |data| serde_json::from_str(&data).map_err(|_| Failure::Internal),
    )
}
/// Returns all `id` has cached in `shared` as one value, to tell whether a
/// sync moved it: equal maps compare equal whatever order they were kept in.
/// # Errors
/// Returns Internal for database, decoding or encoding failures.
pub(super) fn snapshot(shared: &Shared, id: KaneoAccountId) -> Result<serde_json::Value, Failure> {
    serde_json::to_value((tables(shared, id)?, tasks(shared, id)?)).map_err(|_| Failure::Internal)
}
/// Saves `tables` for `id` in `shared`, returning metadata reconciled with surviving issue rows.
/// # Errors
/// Returns Internal for encoding or database failures.
pub(super) fn save_tables(
    shared: &Shared,
    id: KaneoAccountId,
    tables: &Tables,
) -> Result<Tables, Failure> {
    shared
        .state
        .store()
        .local(|sql| write_tables(sql, id, tables))
        .map_err(|_| Failure::Internal)
}

/// Removes vanished projects and unreferenced issue labels for `id` in `sql`, returning the normalized `tables`.
/// # Errors
/// Returns SQL or encoding errors, rolling back all row and metadata changes together.
fn write_tables(
    sql: &rusqlite::Transaction<'_>,
    id: KaneoAccountId,
    tables: &Tables,
) -> Result<Tables, crate::store::StoreError> {
    let projects = serde_json::to_string(
        &tables
            .projects
            .iter()
            .map(|project| &project.id)
            .collect::<Vec<_>>(),
    )
    .map_err(|error| crate::store::StoreError::Encode(error.to_string()))?;
    sql.execute("DELETE FROM kaneo_issues WHERE account=?1 AND project NOT IN (SELECT value FROM json_each(?2))",params![id.to_string(),projects])?;
    let ids = sql
        .prepare("SELECT id FROM kaneo_issues WHERE account=?1")?
        .query_map([id.to_string()], |row| row.get::<_, String>(0))?
        .collect::<Result<std::collections::HashSet<_>, _>>()?;
    let normalized = Tables {
        issue_labels: tables
            .issue_labels
            .iter()
            .filter(|(issue, _)| ids.contains(*issue))
            .map(|(issue, labels)| (issue.clone(), labels.clone()))
            .collect(),
        ..tables.clone()
    };
    let data = serde_json::to_string(&normalized)
        .map_err(|error| crate::store::StoreError::Encode(error.to_string()))?;
    sql.execute("INSERT INTO kaneo_metadata(account,data) VALUES(?1,?2) ON CONFLICT(account) DO UPDATE SET data=excluded.data",params![id.to_string(),data])?;
    Ok(normalized)
}

/// Reads all cached tasks for `id` in `shared`.
/// # Errors
/// Returns Internal for corrupt storage.
pub(super) fn tasks(shared: &Shared, id: KaneoAccountId) -> Result<Vec<Task>, Failure> {
    let values = shared
        .state
        .store()
        .read(|db| {
            let mut stmt =
                db.prepare("SELECT data FROM kaneo_issues WHERE account=?1 ORDER BY id")?;
            Ok(stmt
                .query_map([id.to_string()], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?)
        })
        .map_err(|_| Failure::Internal)?;
    values
        .into_iter()
        .map(|data| serde_json::from_str(&data).map_err(|_| Failure::Internal))
        .collect()
}
/// Writes complete `tasks` for one `project` through `id` in `shared`, returning reconciled `tables`.
/// # Errors
/// Returns Internal if encoding or the atomic replacement fails.
pub(super) fn replace(
    shared: &Shared,
    id: KaneoAccountId,
    project: &str,
    tasks: &[Task],
    tables: &Tables,
) -> Result<Tables, Failure> {
    let values = tasks
        .iter()
        .map(|t| {
            Ok((
                t.id.clone(),
                serde_json::to_string(t).map_err(|_| Failure::Internal)?,
            ))
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "DELETE FROM kaneo_issues WHERE account=?1 AND project=?2",
                params![id.to_string(), project],
            )?;
            for (task, data) in &values {
                sql.execute(
                    "INSERT INTO kaneo_issues(account,id,project,data) VALUES(?1,?2,?3,?4)",
                    params![id.to_string(), task, project, data],
                )?;
            }
            write_tables(sql, id, tables)
        })
        .map_err(|_| Failure::Internal)
}

/// Returns `id`'s durable source timestamp and failure from `shared`.
/// # Errors
/// Returns Internal for storage errors.
pub(super) fn source(shared: &Shared, id: KaneoAccountId) -> Result<SourceRecord, Failure> {
    let record: Option<(Option<i64>, Option<String>, Option<i64>)> = shared
        .state
        .store()
        .read(|db| {
            Ok(db
                .query_row(
                    "SELECT fetched_at,failure,failure_since FROM tracker_sources WHERE source=?1",
                    [format!("kaneo:{id}")],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()?)
        })
        .map_err(|_| Failure::Internal)?;
    let (at, error, since) = record.unwrap_or_default();
    Ok((
        at,
        error
            .map(|text| serde_json::from_str(&text).map_err(|_| Failure::Internal))
            .transpose()?,
        since,
    ))
}
/// Records `id`'s refresh result in `shared`, keeping the last good timestamp on
/// `failure`. Writes nothing for an account that is gone, in the one statement,
/// so that a sync outliving a sign-out leaves no source behind.
/// # Errors
/// Returns Internal for encoding or storage errors.
pub(super) fn put_source(
    shared: &Shared,
    id: KaneoAccountId,
    failure: Option<ensemblr_protocol::TrackerProblem>,
) -> Result<(), Failure> {
    let now = chrono::Utc::now().timestamp_millis();
    let encoded = failure
        .map(|p| serde_json::to_string(&p).map_err(|_| Failure::Internal))
        .transpose()?;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO tracker_sources(source,fetched_at,failure,failure_since) \
             SELECT ?1, CASE WHEN ?2 IS NULL THEN ?3 END, ?2, CASE WHEN ?2 IS NOT NULL THEN ?3 END \
             WHERE EXISTS (SELECT 1 FROM kaneo_accounts WHERE id=?4) \
             ON CONFLICT(source) DO UPDATE SET \
             fetched_at=coalesce(excluded.fetched_at,tracker_sources.fetched_at), \
             failure=excluded.failure, \
             failure_since=CASE WHEN excluded.failure IS NOT NULL \
             THEN coalesce(tracker_sources.failure_since,excluded.failure_since) END",
                params![format!("kaneo:{id}"), encoded, now, id.to_string()],
            )?;
            Ok(())
        })
        .map_err(|_| Failure::Internal)
}

/// A source timestamp, shared failure and failure onset.
pub(super) type SourceRecord = (
    Option<i64>,
    Option<ensemblr_protocol::TrackerProblem>,
    Option<i64>,
);

/// Keeps the successful write `task` for `id` in `shared` without replacing its project's other rows.
/// # Errors
/// Returns Internal if encoding or the local write fails.
pub(super) fn upsert(shared: &Shared, id: KaneoAccountId, task: &Task) -> Result<(), Failure> {
    let data = serde_json::to_string(task).map_err(|_| Failure::Internal)?;
    shared.state.store().local(|sql| {
        sql.execute("INSERT INTO kaneo_issues(account,id,project,data) VALUES(?1,?2,?3,?4) ON CONFLICT(account,id) DO UPDATE SET project=excluded.project,data=excluded.data",params![id.to_string(),task.id,task.project_id,data])?;
        Ok(())
    }).map_err(|_|Failure::Internal)
}
