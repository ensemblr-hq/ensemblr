//! What the store says of a whole Environment's automations rather than of one
//! Project's: which runs are still open, whether anything is on, and what a
//! daemon's start and a Fleet's leave change at once (ADR 0276).

use ensemblr_core::{AutomationRunId, ProjectId};
use rusqlite::{Connection, Transaction, params};

use super::{STOPPED_REASON, corrupt};
use crate::store::{Store, StoreError};

/// Every run that is queued or running, with its Project, oldest first.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or a row is corrupt.
pub(crate) fn unfinished(store: &Store) -> Result<Vec<(ProjectId, AutomationRunId)>, StoreError> {
    store.read(|connection| {
        let mut query = connection.prepare_cached(
            "SELECT project, id FROM automation_runs
             WHERE outcome IN ('queued', 'running') ORDER BY rowid",
        )?;
        let rows = query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.map(|row| {
            let (project, run) = row?;
            Ok((
                project.parse().map_err(|_| corrupt("project", &project))?,
                run.parse().map_err(|_| corrupt("id", &run))?,
            ))
        })
        .collect()
    })
}

/// Whether the user has any automation on here.
///
/// # Errors
///
/// A [`StoreError`] when the read fails.
pub(crate) fn any_enabled(store: &Store) -> Result<bool, StoreError> {
    store.read(|connection: &Connection| {
        Ok(connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM automation_enabled)",
            [],
            |row| row.get(0),
        )?)
    })
}

/// Turns every automation off in the transaction `sql`.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(crate) fn disable_all(sql: &Transaction<'_>) -> Result<(), StoreError> {
    sql.execute("DELETE FROM automation_enabled", [])?;
    Ok(())
}

/// Marks every run left queued or running by a daemon that stopped
/// `cancelled`, reason [`STOPPED_REASON`]: its job is gone, so it no longer
/// holds its Project.
///
/// # Returns
///
/// The Projects that had such a run.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(crate) fn cancel_stale(store: &mut Store, at: i64) -> Result<Vec<ProjectId>, StoreError> {
    store.local(|sql| {
        let mut query = sql.prepare_cached(
            "UPDATE automation_runs
             SET outcome = 'cancelled', ended_at = ?1, reason = ?2
             WHERE outcome IN ('queued', 'running')
             RETURNING project",
        )?;
        let rows = query.query_map(params![at, STOPPED_REASON], |row| row.get::<_, String>(0))?;
        let mut projects = Vec::new();
        for row in rows {
            let text = row?;
            let project: ProjectId = text.parse().map_err(|_| corrupt("project", &text))?;
            if !projects.contains(&project) {
                projects.push(project);
            }
        }
        Ok(projects)
    })
}
