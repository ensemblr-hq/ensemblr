//! Reads and writes the projections kept in the store's local tables.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ensemblr_core::layers::{PersonalSetting, PersonalSettings};
use ensemblr_core::{ProjectId, WorkspaceId};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use super::{ArchiveRow, ProjectPlace, SetupMark, StoreError, WorkspacePlace};

/// `path` as the text a local table keeps.
///
/// # Errors
///
/// The path is not valid UTF-8.
pub(crate) fn text(path: &Path) -> Result<&str, StoreError> {
    path.to_str()
        .ok_or_else(|| StoreError::Encode(format!("{} as UTF-8", path.display())))
}

/// Inserts `place` for `project` in `sql`.
pub(crate) fn put_project_place(
    sql: &Transaction<'_>,
    project: ProjectId,
    place: &ProjectPlace,
) -> Result<(), StoreError> {
    sql.execute(
        "INSERT INTO project_places (project, path, slug, cloned) VALUES (?1, ?2, ?3, ?4)",
        params![
            project.to_string(),
            text(&place.path)?,
            place.slug,
            place.cloned
        ],
    )?;
    Ok(())
}

/// Forgets `project`'s place, its personal overrides and the Issue links
/// picked under its own id in `sql`.
pub(crate) fn drop_project(sql: &Transaction<'_>, project: ProjectId) -> Result<(), StoreError> {
    forget(
        sql,
        ("project", &project.to_string()),
        &["project_places", "personal_settings"],
    )?;
    crate::integrations::links::drop_project(sql, project)
}

/// Inserts `place` for `workspace` in `sql`.
pub(crate) fn put_workspace_place(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    place: &WorkspacePlace,
) -> Result<(), StoreError> {
    sql.execute(
        "INSERT INTO workspace_places (workspace, path, slug, port) VALUES (?1, ?2, ?3, ?4)",
        params![
            workspace.to_string(),
            text(&place.path)?,
            place.slug,
            place.port
        ],
    )?;
    Ok(())
}

/// Forgets this Machine's local rows for `workspace` in transaction `sql`,
/// including review comment positions, pull request snapshots and threads.
///
/// # Errors
///
/// Returns a store error if any deletion fails.
pub(crate) fn drop_workspace(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
) -> Result<(), StoreError> {
    forget(
        sql,
        ("workspace", &workspace.to_string()),
        &[
            "workspace_places",
            "setup_marks",
            "archives",
            "compute_runs",
            "comment_positions",
            "pr_snapshots",
            "github_threads",
            "automation_interrupted",
        ],
    )
}

/// Deletes the rows of `tables` whose `column` is `id` in `sql`.
fn forget(
    sql: &Transaction<'_>,
    (column, id): (&str, &str),
    tables: &[&str],
) -> Result<(), StoreError> {
    for table in tables {
        sql.execute(
            &format!("DELETE FROM {table} WHERE {column} = ?1"),
            params![id],
        )?;
    }
    Ok(())
}

/// Writes `workspace`'s setup `mark` in `sql`, or clears it with `None`.
pub(crate) fn put_mark(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    mark: Option<&SetupMark>,
) -> Result<(), StoreError> {
    let id = workspace.to_string();
    match mark {
        Some(mark) => sql.execute(
            "INSERT OR REPLACE INTO setup_marks (workspace, command, fingerprint, completed_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                mark.command,
                mark.fingerprint.as_slice(),
                mark.completed_at
            ],
        )?,
        None => sql.execute("DELETE FROM setup_marks WHERE workspace = ?1", params![id])?,
    };
    Ok(())
}

/// Stores the archive `row` for `workspace` in `sql`.
pub(crate) fn put_archive(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    row: &ArchiveRow,
) -> Result<(), StoreError> {
    let files = row.files_dir.as_deref().map(text).transpose()?;
    let bytes = i64::try_from(row.bytes_reclaimed).unwrap_or(i64::MAX);
    sql.execute(
        "INSERT OR REPLACE INTO archives
         (workspace, directory, snapshot_ref, branch_deleted, files_dir, bytes_reclaimed, archived_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            workspace.to_string(),
            text(&row.directory)?,
            row.snapshot_ref,
            row.branch_deleted,
            files,
            bytes,
            row.archived_at
        ],
    )?;
    Ok(())
}

/// Returns the local setting for `key` from `connection`, if present.
pub(crate) fn local_setting(
    connection: &Connection,
    key: &str,
) -> Result<Option<String>, StoreError> {
    Ok(connection
        .query_row(
            "SELECT value FROM local_settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?)
}

/// Sets the local setting for `key` to `value` in `sql`, or removes it
/// when `value` is `None`.
pub(crate) fn put_local_setting(
    sql: &Transaction<'_>,
    key: &str,
    value: Option<&str>,
) -> Result<(), StoreError> {
    match value {
        Some(value) => sql.execute(
            "INSERT OR REPLACE INTO local_settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?,
        None => sql.execute("DELETE FROM local_settings WHERE key = ?1", params![key])?,
    };
    Ok(())
}

/// Writes `setting` as a personal override for `project` in `sql`, or
/// clears the override if the setting has no value.
pub(crate) fn put_personal(
    sql: &Transaction<'_>,
    project: ProjectId,
    setting: &PersonalSetting,
) -> Result<(), StoreError> {
    let encoded =
        serde_json::to_value(setting).map_err(|error| StoreError::Encode(error.to_string()))?;
    let key = encoded
        .get("key")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| StoreError::Encode("a personal setting's key".to_owned()))?;
    let value = encoded.get("value").unwrap_or(&serde_json::Value::Null);
    if value.is_null() {
        sql.execute(
            "DELETE FROM personal_settings WHERE project = ?1 AND key = ?2",
            params![project.to_string(), key],
        )?;
    } else {
        sql.execute(
            "INSERT OR REPLACE INTO personal_settings (project, key, value) VALUES (?1, ?2, ?3)",
            params![project.to_string(), key, value.to_string()],
        )?;
    }
    Ok(())
}

/// Returns `(id, path, slug, number)` for each place row that `sql`
/// selects on `connection`. The number is a Project's `cloned` flag or
/// a Workspace's `port`.
pub(super) fn places(
    connection: &Connection,
    sql: &str,
) -> Result<Vec<(String, PathBuf, String, i64)>, StoreError> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get(0)?,
            PathBuf::from(row.get::<_, String>(1)?),
            row.get(2)?,
            row.get(3)?,
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Reads the setup marks with valid Workspace IDs and fingerprints from `connection`.
pub(super) fn setup_marks(
    connection: &Connection,
) -> Result<HashMap<WorkspaceId, SetupMark>, StoreError> {
    let mut statement = connection
        .prepare("SELECT workspace, command, fingerprint, completed_at FROM setup_marks")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Vec<u8>>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut marks = HashMap::new();
    for row in rows {
        let (id, command, fingerprint, completed_at) = row?;
        if let (Ok(id), Ok(fingerprint)) = (id.parse(), <[u8; 32]>::try_from(fingerprint)) {
            marks.insert(
                id,
                SetupMark {
                    command,
                    fingerprint,
                    completed_at,
                },
            );
        }
    }
    Ok(marks)
}

/// Reads the archive rows with valid Workspace IDs from `connection`.
pub(super) fn archives(
    connection: &Connection,
) -> Result<HashMap<WorkspaceId, ArchiveRow>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT workspace, directory, snapshot_ref, branch_deleted, files_dir, bytes_reclaimed, archived_at
         FROM archives",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            ArchiveRow {
                directory: PathBuf::from(row.get::<_, String>(1)?),
                snapshot_ref: row.get(2)?,
                branch_deleted: row.get(3)?,
                files_dir: row.get::<_, Option<String>>(4)?.map(PathBuf::from),
                bytes_reclaimed: u64::try_from(row.get::<_, i64>(5)?).unwrap_or(0),
                archived_at: row.get(6)?,
            },
        ))
    })?;
    let mut archives = HashMap::new();
    for row in rows {
        let (id, archive) = row?;
        if let Ok(id) = id.parse() {
            archives.insert(id, archive);
        }
    }
    Ok(archives)
}

/// Reads the personal settings that can be decoded from `connection`, grouped by Project.
pub(super) fn personal_settings(
    connection: &Connection,
) -> Result<HashMap<ProjectId, PersonalSettings>, StoreError> {
    let mut statement = connection.prepare("SELECT project, key, value FROM personal_settings")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut settings: HashMap<ProjectId, PersonalSettings> = HashMap::new();
    for row in rows {
        let (id, key, value) = row?;
        let Ok(id) = id.parse() else { continue };
        let read = serde_json::from_str::<serde_json::Value>(&value).and_then(|value| {
            serde_json::from_value::<PersonalSetting>(
                serde_json::json!({ "key": key, "value": value }),
            )
        });
        match read {
            Ok(setting) => {
                let entry = settings.entry(id).or_default();
                *entry = entry.with(setting);
            }
            Err(error) => {
                tracing::warn!(%error, %id, key, "skipping an unreadable personal setting");
            }
        }
    }
    Ok(settings)
}
