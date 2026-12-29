//! Repository identities retained until a Project's automation work drains.

use ensemblr_core::ProjectId;
use rusqlite::{Transaction, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// Charges `project` to its captured `repository` in the run's transaction `sql`.
/// Missing remotes use the empty key. Returns a store error on failure.
pub(crate) fn charge(
    sql: &Transaction<'_>,
    project: ProjectId,
    repository: Option<&str>,
) -> Result<(), StoreError> {
    sql.execute(
        "INSERT OR IGNORE INTO automation_charges (project, repository) VALUES (?1, ?2)",
        params![project.to_string(), repository.unwrap_or_default()],
    )?;
    Ok(())
}

/// Every charge in `shared`: a Project and the repository its work is charged to.
/// Returns a store error for a failed read or a corrupt id.
pub(crate) fn all(shared: &Shared) -> Result<Vec<(ProjectId, String)>, StoreError> {
    shared.state.store().read(|sql| {
        let mut query = sql.prepare("SELECT project, repository FROM automation_charges")?;
        let rows = query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.map(|row| {
            let (project, repository) = row?;
            let project = project
                .parse()
                .map_err(|_| StoreError::Encode("invalid charged Project".to_owned()))?;
            Ok((project, repository))
        })
        .collect()
    })
}

/// Returns Projects charged to `repository` in `shared`, including its current clones.
/// The default scope includes only repositories without a row. Errors hold stops.
pub(crate) fn charged(
    shared: &Shared,
    repository: Option<&str>,
) -> Result<Vec<ProjectId>, StoreError> {
    let list = shared.fleet.list();
    let in_scope = |key: &str| {
        repository.map_or_else(|| !list.repositories.contains_key(key), |own| own == key)
    };
    let mut projects: Vec<_> = all(shared)?
        .into_iter()
        .filter(|(_, key)| in_scope(key))
        .map(|(project, _)| project)
        .collect();
    let current: Vec<_> = shared.state.records().projects.keys().copied().collect();
    for project in current {
        match crate::fleet::runner::repository(shared, project) {
            Ok(key) if in_scope(key.as_deref().unwrap_or_default()) => projects.push(project),
            Err(_) => projects.push(project),
            _ => {}
        }
    }
    projects.sort_unstable();
    projects.dedup();
    Ok(projects)
}

/// Deletes old charges of the drained `project` from `shared`; errors keep them held.
pub(crate) fn clear(shared: &Shared, project: ProjectId) -> Result<(), StoreError> {
    shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM automation_charges WHERE project = ?1",
            [project.to_string()],
        )?;
        Ok(())
    })
}
