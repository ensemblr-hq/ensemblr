//! Secret rows (plan §2.8): a variable's name, scope and length in
//! `secret_rows`, its value in the keyring under `env:<scope>:<id>:<NAME>`,
//! written once and never answered back. A name is refused unless it can
//! be a variable's and isn't one of the reserved `ENSEMBLR_*`. With no store
//! that takes it the write is refused; nothing is stored weakly in silence.
//! The rows of a Project or a Workspace that is gone are swept, with their
//! values, before any row is read.

use ensemblr_core::integrations::{SecretScope, valid_env_name};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{Failure, IntegrationsFailure, SecretRow};
use ensemblr_secrets::Secret;
use rusqlite::params;

use crate::integrations::local::keys;
use crate::shared::Shared;
use crate::store::StoreError;

/// A scope as `secret_rows` keeps it.
fn columns(scope: SecretScope) -> (&'static str, String) {
    match scope {
        SecretScope::App => ("app", String::new()),
        SecretScope::Repository(project) => ("repository", project.to_string()),
        SecretScope::Workspace(workspace) => ("workspace", workspace.to_string()),
    }
}

/// The scope `secret_rows` names, if it still parses.
fn scope_of(scope: &str, id: &str) -> Option<SecretScope> {
    match scope {
        "app" => Some(SecretScope::App),
        "repository" => id.parse().ok().map(SecretScope::Repository),
        "workspace" => id.parse().ok().map(SecretScope::Workspace),
        _ => None,
    }
}

fn internal(error: &StoreError) -> Failure {
    tracing::warn!(%error, "the Secret rows couldn't be read or written");
    Failure::Internal
}

/// Refuses a scope whose Project or Workspace this Machine doesn't have.
fn known(shared: &Shared, scope: SecretScope) -> Result<(), Failure> {
    let records = shared.state.records();
    match scope {
        SecretScope::Repository(project) if !records.projects.contains_key(&project) => {
            Err(Failure::UnknownProject { project })
        }
        SecretScope::Workspace(workspace) if !records.workspaces.contains_key(&workspace) => {
            Err(Failure::UnknownWorkspace { workspace })
        }
        SecretScope::App | SecretScope::Repository(_) | SecretScope::Workspace(_) => Ok(()),
    }
}

/// `scope`'s rows, by name.
pub(crate) async fn list(shared: &Shared, scope: SecretScope) -> Result<Vec<SecretRow>, Failure> {
    sweep(shared).await;
    let (kind, id) = columns(scope);
    shared
        .state
        .store()
        .read(|sql| {
            let mut statement = sql.prepare(
                "SELECT name, length, updated_at FROM secret_rows \
                 WHERE scope = ?1 AND scope_id = ?2 ORDER BY name",
            )?;
            let rows = statement.query_map(params![kind, id], |row| {
                Ok(SecretRow {
                    name: row.get(0)?,
                    length: row.get(1)?,
                    updated_at: row.get(2)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .map_err(|error| internal(&error))
}

/// Sets `name` in `scope` to `value`: the value to the keyring, then the
/// row.
pub(crate) async fn set(
    shared: &Shared,
    scope: SecretScope,
    name: &str,
    value: Secret,
) -> Result<(), Failure> {
    valid_env_name(name).map_err(|problem| {
        Failure::Integrations(IntegrationsFailure::InvalidEnvName { name: problem })
    })?;
    known(shared, scope)?;
    let label = format!("Secret {name}");
    let (kind, id) = columns(scope);
    let length = u32::try_from(value.len()).unwrap_or(u32::MAX);
    let now = chrono::Utc::now().to_rfc3339();
    shared
        .integrations
        .keyring
        .set_and_commit(&keys::secret_row(scope, name), &label, &value, || {
            shared
                .state
                .store()
                .local(|sql| {
                    sql.execute(
                        "INSERT INTO secret_rows (scope, scope_id, name, length, updated_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (scope, scope_id, name) \
                         DO UPDATE SET length = excluded.length, updated_at = excluded.updated_at",
                        params![kind, id, name, length, now],
                    )?;
                    Ok(())
                })
                .map_err(|error| internal(&error))
        })
        .await
}

/// Removes `name` from `scope`: the value, then the row.
pub(crate) async fn delete(shared: &Shared, scope: SecretScope, name: &str) -> Result<(), Failure> {
    shared
        .integrations
        .keyring
        .delete_and_commit(
            &keys::secret_row(scope, name),
            &format!("Secret {name}"),
            || {
                let (kind, id) = columns(scope);
                shared
                    .state
                    .store()
                    .local(|sql| {
                        sql.execute(
                        "DELETE FROM secret_rows WHERE scope = ?1 AND scope_id = ?2 AND name = ?3",
                        params![kind, id, name],
                    )?;
                        Ok(())
                    })
                    .map_err(|error| internal(&error))
            },
        )
        .await
}

/// The rows a process of `workspace` of `project` gets: the app's, then the
/// repository's, then the Workspace's, a narrower one winning by name.
pub(crate) fn names_for(
    shared: &Shared,
    project: ProjectId,
    workspace: WorkspaceId,
) -> Vec<(SecretScope, String)> {
    names_in(
        shared,
        &[
            SecretScope::App,
            SecretScope::Repository(project),
            SecretScope::Workspace(workspace),
        ],
    )
}

/// The rows a process of `project` outside any Workspace gets: the app's,
/// then the repository's, the narrower winning by name.
pub(crate) fn names_for_project(shared: &Shared, project: ProjectId) -> Vec<(SecretScope, String)> {
    names_in(
        shared,
        &[SecretScope::App, SecretScope::Repository(project)],
    )
}

/// The rows of `scopes`, widest first, a later scope winning by name.
fn names_in(shared: &Shared, scopes: &[SecretScope]) -> Vec<(SecretScope, String)> {
    let read = shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT name FROM secret_rows WHERE scope = ?1 AND scope_id = ?2 ORDER BY name",
        )?;
        let mut names: Vec<(SecretScope, String)> = Vec::new();
        for &scope in scopes {
            let (kind, id) = columns(scope);
            let rows = statement.query_map(params![kind, id], |row| row.get::<_, String>(0))?;
            for name in rows {
                let name = name?;
                names.retain(|(_, held)| *held != name);
                names.push((scope, name));
            }
        }
        Ok(names)
    });
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "the Secret rows couldn't be read; a process starts without them");
        Vec::new()
    })
}

/// Deletes the rows, and their values, of the Projects and Workspaces this
/// Machine no longer has.
async fn sweep(shared: &Shared) {
    let rows = shared.state.store().read(|sql| {
        let mut statement =
            sql.prepare("SELECT scope, scope_id, name FROM secret_rows WHERE scope != 'app'")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    });
    let Ok(rows) = rows else { return };
    let gone: Vec<(SecretScope, String)> = {
        let records = shared.state.records();
        rows.into_iter()
            .filter_map(|(kind, id, name)| Some((scope_of(&kind, &id)?, name)))
            .filter(|(scope, _)| match scope {
                SecretScope::App => false,
                SecretScope::Repository(project) => !records.projects.contains_key(project),
                SecretScope::Workspace(workspace) => !records.workspaces.contains_key(workspace),
            })
            .collect()
    };
    for (scope, name) in gone {
        if delete(shared, scope, &name).await.is_ok() {
            tracing::info!(
                name = name.as_str(),
                "a gone scope's Secret row was removed"
            );
        }
    }
}
