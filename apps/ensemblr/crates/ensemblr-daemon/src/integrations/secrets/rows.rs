//! Secret rows (plan §2.8): a variable's name, scope and length in
//! `secret_rows`, its value in the keyring, written once and never answered
//! back. A name is refused unless it can be a variable's and isn't one of the
//! reserved `ENSEMBLR_*`. With no store that takes it the write is refused;
//! nothing is stored weakly in silence. The Machine's own rows of a Project or
//! a Workspace that is gone are swept, with their values, before any row is
//! read.
//!
//! In a Fleet (ADR 0259) a row of the app or of a Project is shared, unless it
//! is marked "Only on this Machine". A shared row sits apart, under the app or
//! under the Project's normalised `origin`, where no sweep reaches it, and a
//! Project that has the same `origin` later finds it.

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::{SecretScope, valid_env_name};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{Failure, IntegrationsFailure, SecretRow, SecretRowReach};
use ensemblr_secrets::{Key, Secret};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use crate::fleet::items::{self, Change};
use crate::integrations::local::keys;
use crate::shared::Shared;
use crate::store::StoreError;

/// Where a row sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    /// This Machine's own, under its scope.
    Own(SecretScope),
    /// Shared with the Fleet, for the app.
    SharedApp,
    /// Shared with the Fleet, for the Projects of this normalised `origin`.
    SharedOrigin(String),
}

/// The normalised `origin` of `project`'s checkout; `None` when this Machine
/// doesn't have the Project or it has no usable `origin`.
fn origin_of(shared: &Shared, project: ProjectId) -> Option<String> {
    let path = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())?;
    crate::projects::origin_key_of(&path)
}

impl Place {
    /// The place as `secret_rows` keeps it: its `scope` and `scope_id`.
    fn columns(&self) -> (&'static str, String) {
        match self {
            Self::Own(SecretScope::App) => ("app", String::new()),
            Self::Own(SecretScope::Repository(project)) => ("repository", project.to_string()),
            Self::Own(SecretScope::Workspace(workspace)) => ("workspace", workspace.to_string()),
            Self::SharedApp => ("fleet_app", String::new()),
            Self::SharedOrigin(origin) => ("fleet_origin", origin.clone()),
        }
    }

    /// The place `secret_rows` names by `scope` and `id`, if it still parses.
    fn of_columns(scope: &str, id: &str) -> Option<Self> {
        match scope {
            "app" => Some(Self::Own(SecretScope::App)),
            "repository" => id
                .parse()
                .ok()
                .map(|project| Self::Own(SecretScope::Repository(project))),
            "workspace" => id
                .parse()
                .ok()
                .map(|workspace| Self::Own(SecretScope::Workspace(workspace))),
            "fleet_app" => Some(Self::SharedApp),
            "fleet_origin" => Some(Self::SharedOrigin(id.to_owned())),
            _ => None,
        }
    }

    /// Where the keyring keeps the value of the row `name` here.
    pub(crate) fn key(&self, name: &str) -> Key {
        match self {
            Self::Own(scope) => keys::secret_row(*scope, name),
            Self::SharedApp => keys::shared_app_row(name),
            Self::SharedOrigin(origin) => keys::shared_origin_row(origin, name),
        }
    }

    /// What the Fleet calls the row `name` at this place; `None` for one of
    /// the Machine's own.
    pub(crate) fn item(&self, name: &str) -> Option<ItemKey> {
        let name = name.to_owned();
        match self {
            Self::SharedApp => Some(ItemKey::AppRow { name }),
            Self::SharedOrigin(origin) => Some(ItemKey::ProjectRow {
                origin: origin.clone(),
                name,
            }),
            Self::Own(_) => None,
        }
    }

    /// Where the shared row `key` names sits, and its variable's name; `None`
    /// for an account.
    pub(crate) fn shared(key: &ItemKey) -> Option<(Self, String)> {
        match key {
            ItemKey::AppRow { name } => Some((Self::SharedApp, name.clone())),
            ItemKey::ProjectRow { origin, name } => {
                Some((Self::SharedOrigin(origin.clone()), name.clone()))
            }
            _ => None,
        }
    }

    /// Where `scope`'s shared rows sit; `None` for a Workspace's, which are
    /// never shared, and for a Project of `shared` with no usable `origin`.
    pub(crate) fn of_scope(shared: &Shared, scope: SecretScope) -> Option<Self> {
        match scope {
            SecretScope::App => Some(Self::SharedApp),
            SecretScope::Repository(project) => origin_of(shared, project).map(Self::SharedOrigin),
            SecretScope::Workspace(_) => None,
        }
    }

    /// The places of this Machine's own rows that the shared place covers: the
    /// app's, or those of every Project `shared` has with that `origin`.
    pub(crate) fn own_places(&self, shared: &Shared) -> Vec<Self> {
        match self {
            Self::Own(scope) => vec![Self::Own(*scope)],
            Self::SharedApp => vec![Self::Own(SecretScope::App)],
            Self::SharedOrigin(origin) => {
                let projects: Vec<ProjectId> =
                    shared.state.records().projects.keys().copied().collect();
                projects
                    .into_iter()
                    .filter(|project| origin_of(shared, *project).as_ref() == Some(origin))
                    .map(|project| Self::Own(SecretScope::Repository(project)))
                    .collect()
            }
        }
    }
}

/// A row's place and name.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    /// Where it sits.
    pub(crate) place: Place,
    /// The variable's name.
    pub(crate) name: String,
    /// Marked "Only on this Machine".
    only_here: bool,
}

impl Row {
    /// Whether this is the row `name` at `place`.
    pub(crate) fn is(&self, place: &Place, name: &str) -> bool {
        self.place == *place && self.name == name
    }

    /// The scope of one of the Machine's own rows that is not marked, which
    /// may be shared; `None` for any other.
    pub(crate) fn unshared_scope(&self) -> Option<SecretScope> {
        match self.place {
            Place::Own(scope) if !self.only_here => Some(scope),
            _ => None,
        }
    }
}

/// Every row of `shared`, by scope and name.
///
/// # Errors
///
/// When the table can't be read.
pub(crate) fn all(shared: &Shared) -> Result<Vec<Row>, StoreError> {
    shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT scope, scope_id, name, only_here FROM secret_rows \
             ORDER BY scope, scope_id, name",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, bool>(3)?,
            ))
        })?;
        let mut all = Vec::new();
        for row in rows {
            let (scope, id, name, only_here) = row?;
            let place = Place::of_columns(&scope, &id)
                .ok_or_else(|| StoreError::Encode("invalid Secret row place".into()))?;
            all.push(Row {
                place,
                name,
                only_here,
            });
        }
        Ok(all)
    })
}

/// How many rows the Fleet shares, as `shared` holds them.
pub(crate) fn shared_count(shared: &Shared) -> u32 {
    let read = shared.state.store().read(|sql| {
        Ok(sql.query_row(
            "SELECT count(*) FROM secret_rows WHERE scope IN ('fleet_app', 'fleet_origin')",
            [],
            |row| row.get::<_, u32>(0),
        )?)
    });
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't count the shared Secret rows");
        0
    })
}

/// One row as the tables hold it: its mark and when it was set.
struct Stored {
    only_here: bool,
    updated_at: String,
}

/// The row `name` at `place`, read from `sql`.
///
/// # Errors
///
/// When the table can't be read.
fn find(sql: &Connection, place: &Place, name: &str) -> Result<Option<Stored>, StoreError> {
    let (scope, id) = place.columns();
    Ok(sql
        .query_row(
            "SELECT only_here, updated_at FROM secret_rows \
             WHERE scope = ?1 AND scope_id = ?2 AND name = ?3",
            params![scope, id, name],
            |row| {
                Ok(Stored {
                    only_here: row.get(0)?,
                    updated_at: row.get(1)?,
                })
            },
        )
        .optional()?)
}

/// When the row `name` at `place` of `shared` was set; `None` when there is no
/// such row.
///
/// # Errors
///
/// When the table can't be read.
pub(crate) fn updated_at(
    shared: &Shared,
    place: &Place,
    name: &str,
) -> Result<Option<String>, StoreError> {
    let read = shared.state.store().read(|sql| find(sql, place, name))?;
    Ok(read.map(|row| row.updated_at))
}

/// The length `secret_rows` keeps for `value`.
pub(crate) fn length(value: &Secret) -> u32 {
    u32::try_from(value.len()).unwrap_or(u32::MAX)
}

/// Writes the row `name` at `place`: its `length`, when it was set and
/// whether it is marked "Only on this Machine".
///
/// # Errors
///
/// When the table can't be written.
pub(crate) fn upsert(
    sql: &Transaction<'_>,
    place: &Place,
    name: &str,
    length: u32,
    updated_at: &str,
    only_here: bool,
) -> Result<(), StoreError> {
    let (scope, id) = place.columns();
    sql.execute(
        "INSERT INTO secret_rows (scope, scope_id, name, length, updated_at, only_here) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (scope, scope_id, name) \
         DO UPDATE SET length = excluded.length, updated_at = excluded.updated_at, \
         only_here = excluded.only_here",
        params![scope, id, name, length, updated_at, only_here],
    )?;
    Ok(())
}

/// Removes the row `name` at `place` from the table.
///
/// # Errors
///
/// When the table can't be written.
pub(crate) fn remove(sql: &Transaction<'_>, place: &Place, name: &str) -> Result<(), StoreError> {
    let (scope, id) = place.columns();
    sql.execute(
        "DELETE FROM secret_rows WHERE scope = ?1 AND scope_id = ?2 AND name = ?3",
        params![scope, id, name],
    )?;
    Ok(())
}

/// Sets the "Only on this Machine" mark of the row `name` at `place` to
/// `only_here`.
///
/// # Errors
///
/// When the table can't be written.
pub(crate) fn mark(
    sql: &Transaction<'_>,
    place: &Place,
    name: &str,
    only_here: bool,
) -> Result<(), StoreError> {
    let (scope, id) = place.columns();
    sql.execute(
        "UPDATE secret_rows SET only_here = ?4 \
         WHERE scope = ?1 AND scope_id = ?2 AND name = ?3",
        params![scope, id, name, only_here],
    )?;
    Ok(())
}

/// Removes every shared row from the table, as leaving the Fleet does.
///
/// # Errors
///
/// When the table can't be written.
pub(crate) fn remove_shared(sql: &Transaction<'_>) -> Result<(), StoreError> {
    sql.execute(
        "DELETE FROM secret_rows WHERE scope IN ('fleet_app', 'fleet_origin')",
        [],
    )?;
    Ok(())
}

/// Logs `error` and answers it as an internal failure.
fn internal(error: &StoreError) -> Failure {
    tracing::warn!(%error, "the Secret rows couldn't be read or written");
    Failure::Internal
}

/// Runs `work` in one transaction of the local tables.
///
/// # Errors
///
/// `Internal` when it fails.
fn commit(
    shared: &Shared,
    work: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), Failure> {
    shared
        .state
        .store()
        .local(work)
        .map_err(|error| internal(&error))
}

/// The row `name` at `place`.
///
/// # Errors
///
/// `Internal` when the table can't be read.
fn stored(shared: &Shared, place: &Place, name: &str) -> Result<Option<Stored>, Failure> {
    shared
        .state
        .store()
        .read(|sql| find(sql, place, name))
        .map_err(|error| internal(&error))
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

/// The names, lengths and times of the rows at `place`, each with its mark.
///
/// # Errors
///
/// `Internal` when the table can't be read.
fn listed(shared: &Shared, place: &Place) -> Result<Vec<(SecretRow, bool)>, Failure> {
    let (kind, id) = place.columns();
    shared
        .state
        .store()
        .read(|sql| {
            let mut statement = sql.prepare(
                "SELECT name, length, updated_at, only_here FROM secret_rows \
                 WHERE scope = ?1 AND scope_id = ?2",
            )?;
            let rows = statement.query_map(params![kind, id], |row| {
                Ok((
                    SecretRow {
                        name: row.get(0)?,
                        length: row.get(1)?,
                        updated_at: row.get(2)?,
                        reach: SecretRowReach::Shared,
                    },
                    row.get(3)?,
                ))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .map_err(|error| internal(&error))
}

/// Whether an unmarked own row `name` is what this Machine offers the Fleet
/// for `place`: no shared row of that name is here and no stamp, a tombstone's
/// neither, was ever filed for it.
///
/// # Errors
///
/// `Internal` when the tables can't be read.
fn offers(shared: &Shared, place: &Place, name: &str) -> Result<bool, Failure> {
    let Some(key) = place.item(name) else {
        return Ok(false);
    };
    Ok(stored(shared, place, name)?.is_none()
        && items::version(shared, &key)
            .map_err(|error| internal(&error))?
            .is_none())
}

/// `scope`'s rows, by name: the shared ones and this Machine's own, the latter
/// covering a shared one of the same name.
///
/// # Errors
///
/// `Internal` when the table can't be read.
pub(crate) async fn list(shared: &Shared, scope: SecretScope) -> Result<Vec<SecretRow>, Failure> {
    sweep(shared).await;
    let place = items::shared_place(shared, scope);
    let mut rows = BTreeMap::new();
    if let Some(place) = &place {
        for (row, _) in listed(shared, place)? {
            rows.insert(row.name.clone(), row);
        }
    }
    for (row, only_here) in listed(shared, &Place::Own(scope))? {
        let covers_shared = rows.contains_key(&row.name);
        let reach = match &place {
            None => SecretRowReach::Alone,
            Some(place) if only_here || !offers(shared, place, &row.name)? => {
                SecretRowReach::OnlyHere { covers_shared }
            }
            Some(_) => SecretRowReach::Shared,
        };
        rows.insert(row.name.clone(), SecretRow { reach, ..row });
    }
    Ok(rows.into_values().collect())
}

/// The shared place a value set for `name` in `scope` goes to, or `None` for
/// the Machine's own. `held` is the Machine's own row, if there is one, and
/// `only_here` is what [`set`] was asked.
///
/// # Errors
///
/// `Internal` when the tables can't be read.
fn shared_target(
    shared: &Shared,
    scope: SecretScope,
    name: &str,
    held: Option<&Stored>,
    only_here: Option<bool>,
) -> Result<Option<Place>, Failure> {
    let Some(place) = items::shared_place(shared, scope) else {
        return Ok(None);
    };
    let share = match (only_here, held) {
        (Some(only_here), _) => !only_here,
        (None, None) => true,
        (None, Some(row)) => !row.only_here && offers(shared, &place, name)?,
    };
    Ok(share.then_some(place))
}

/// Sets `name` in `scope` to `value`: the value to the keyring, then the row.
/// `only_here` keeps it on this Machine or shares it with the Fleet; `None`
/// leaves a row as it is and shares a new one, or one this Machine
/// [`offers`]: another member may have the old value already. Where nothing
/// can be shared the row is the Machine's own.
///
/// # Errors
///
/// `invalid_env_name`, `unknown_project`, `unknown_workspace`,
/// `keyring_unavailable` or `Internal`.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    scope: SecretScope,
    name: &str,
    value: Secret,
    only_here: Option<bool>,
) -> Result<(), Failure> {
    valid_env_name(name).map_err(|problem| {
        Failure::Integrations(IntegrationsFailure::InvalidEnvName { name: problem })
    })?;
    known(shared, scope)?;
    let turn = shared.fleet.items.lock().await;
    let own = Place::Own(scope);
    let held = stored(shared, &own, name)?;
    let target = shared_target(shared, scope, name, held.as_ref(), only_here)?;
    let now = chrono::Utc::now().to_rfc3339();
    let label = format!("Secret {name}");
    if let Some(place) = target {
        let change = change(shared, &place, name, false)?;
        shared
            .integrations
            .keyring
            .set_and_commit(&place.key(name), &label, &value, || {
                commit(shared, |sql| {
                    upsert(sql, &place, name, length(&value), &now, false)?;
                    remove(sql, &own, name)?;
                    change
                        .iter()
                        .try_for_each(|change| change.record(sql, None))?;
                    if held.is_some()
                        && let Some(key) = place.item(name)
                    {
                        items::record_source(sql, &key, &own.key(name))?;
                    }
                    Ok(())
                })
            })
            .await?;
        if held.is_some() {
            drop(shared.integrations.keyring.delete(&own.key(name)).await);
        }
    } else {
        let marked = only_here.unwrap_or_else(|| held.is_some_and(|row| row.only_here));
        shared
            .integrations
            .keyring
            .set_and_commit(&own.key(name), &label, &value, || {
                commit(shared, |sql| {
                    upsert(sql, &own, name, length(&value), &now, marked)
                })
            })
            .await?;
    }
    drop(turn);
    crate::fleet::share_soon(shared);
    Ok(())
}

/// Returns the change to stamp for row `name` at `place` in `shared`, `deleted` or set.
/// # Errors
/// Returns a failed row read.
fn change(
    shared: &Shared,
    place: &Place,
    name: &str,
    deleted: bool,
) -> Result<Option<Change>, Failure> {
    let Some(key) = place.item(name) else {
        return Ok(None);
    };
    let mut existing = false;
    for own in place.own_places(shared) {
        existing |= stored(shared, &own, name)?.is_some();
    }
    Ok(Some(Change {
        key,
        me: items::me(shared),
        deleted,
        fresh: 0,
        existing,
    }))
}

/// Marks the row `name` of `scope` "Only on this Machine", or shares it, as
/// `only_here` says, without its value being typed again. Marking a shared row
/// keeps a copy here and leaves the Fleet's alone; sharing a marked one makes
/// its value the Fleet's, in place of any other of that name. A name with no
/// row changes nothing.
///
/// # Errors
///
/// `unknown_project`, `unknown_workspace`, `keyring_unavailable` or
/// `Internal`.
pub(crate) async fn share(
    shared: &Arc<Shared>,
    scope: SecretScope,
    name: &str,
    only_here: bool,
) -> Result<(), Failure> {
    known(shared, scope)?;
    let turn = shared.fleet.items.lock().await;
    let own = Place::Own(scope);
    let held = stored(shared, &own, name)?;
    let place = items::shared_place(shared, scope);
    let (from, to, marked) = match (held, place) {
        (Some(_), Some(place)) if !only_here => (own.clone(), place, false),
        (Some(_), _) => {
            commit(shared, |sql| mark(sql, &own, name, only_here))?;
            drop(turn);
            crate::fleet::share_soon(shared);
            return Ok(());
        }
        (None, Some(place)) if only_here => (place, own.clone(), true),
        (None, _) => return Ok(()),
    };
    let Some(row) = stored(shared, &from, name)? else {
        return Ok(());
    };
    move_row(shared, &from, &to, name, marked.then_some(row.updated_at)).await?;
    drop(turn);
    crate::fleet::share_soon(shared);
    Ok(())
}

/// Writes the row `name` of `from` to `to`. With `kept`, the row's own
/// `updated_at`, the copy is marked "Only on this Machine" and `from` stays;
/// without it the row moves and counts as updated now. The caller holds the
/// lock on items.
///
/// # Errors
///
/// `keyring_unavailable` or `Internal`.
async fn move_row(
    shared: &Arc<Shared>,
    from: &Place,
    to: &Place,
    name: &str,
    kept: Option<String>,
) -> Result<(), Failure> {
    let value = shared
        .integrations
        .keyring
        .get(&from.key(name))
        .await?
        .ok_or(Failure::Internal)?;
    let change = change(shared, to, name, false)?;
    let marked = kept.is_some();
    let updated_at = kept.unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
    shared
        .integrations
        .keyring
        .set_and_commit(&to.key(name), &format!("Secret {name}"), &value, || {
            commit(shared, |sql| {
                upsert(sql, to, name, length(&value), &updated_at, marked)?;
                if !marked {
                    remove(sql, from, name)?;
                }
                change
                    .iter()
                    .try_for_each(|change| change.record(sql, None))?;
                if !marked && let Some(key) = to.item(name) {
                    items::record_source(sql, &key, &from.key(name))?;
                }
                Ok(())
            })
        })
        .await?;
    if !marked {
        drop(shared.integrations.keyring.delete(&from.key(name)).await);
    }
    Ok(())
}

/// Removes the row in effect for `name` in `scope`: the Machine's own when it
/// has one, which uncovers a shared one, else the shared one, on every member.
/// An own row this Machine [`offers`] leaves a tombstone, since another member
/// may have it already.
///
/// # Errors
///
/// `keyring_unavailable` or `Internal`.
pub(crate) async fn delete(
    shared: &Arc<Shared>,
    scope: SecretScope,
    name: &str,
) -> Result<(), Failure> {
    let turn = shared.fleet.items.lock().await;
    let own = Place::Own(scope);
    let shared_row = match items::shared_place(shared, scope) {
        Some(place)
            if stored(shared, &own, name)?.is_none() && stored(shared, &place, name)?.is_some() =>
        {
            Some(place)
        }
        _ => None,
    };
    let place = shared_row.unwrap_or(own);
    let mut change = change(shared, &place, name, true)?;
    if change.is_none()
        && items::me(shared).is_some()
        && stored(shared, &place, name)?.is_some_and(|row| !row.only_here)
        && let Some(shared_place) = items::shared_place(shared, scope)
        && offers(shared, &shared_place, name)?
    {
        change = self::change(shared, &shared_place, name, true)?;
    }
    shared
        .integrations
        .keyring
        .delete_and_commit(&place.key(name), &format!("Secret {name}"), || {
            commit(shared, |sql| {
                remove(sql, &place, name)?;
                change
                    .iter()
                    .try_for_each(|change| change.record(sql, None))
            })
        })
        .await?;
    drop(turn);
    crate::fleet::share_soon(shared);
    Ok(())
}

/// The rows a process of `workspace` of `project` gets: the shared app rows,
/// the Machine's own app rows, the Project's shared rows, the Machine's own
/// Project rows and the Workspace's, a later one winning by name.
pub(crate) fn names_for(
    shared: &Shared,
    project: ProjectId,
    workspace: WorkspaceId,
) -> Vec<(Place, String)> {
    let mut places = project_places(shared, project);
    places.push(Place::Own(SecretScope::Workspace(workspace)));
    names_in(shared, &places)
}

/// The rows a process of `project` outside any Workspace gets: as
/// [`names_for`], without a Workspace's.
pub(crate) fn names_for_project(shared: &Shared, project: ProjectId) -> Vec<(Place, String)> {
    names_in(shared, &project_places(shared, project))
}

/// The app's and `project`'s places, widest first.
fn project_places(shared: &Shared, project: ProjectId) -> Vec<Place> {
    let origin = origin_of(shared, project).map(Place::SharedOrigin);
    [
        Some(Place::SharedApp),
        Some(Place::Own(SecretScope::App)),
        origin,
        Some(Place::Own(SecretScope::Repository(project))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The rows of `places`, widest first, a later place winning by name.
fn names_in(shared: &Shared, places: &[Place]) -> Vec<(Place, String)> {
    let read = shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT name FROM secret_rows WHERE scope = ?1 AND scope_id = ?2 ORDER BY name",
        )?;
        let mut names: Vec<(Place, String)> = Vec::new();
        for place in places {
            let (kind, id) = place.columns();
            let rows = statement.query_map(params![kind, id], |row| row.get::<_, String>(0))?;
            for name in rows {
                let name = name?;
                names.retain(|(_, held)| *held != name);
                names.push((place.clone(), name));
            }
        }
        Ok(names)
    });
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "the Secret rows couldn't be read; a process starts without them");
        Vec::new()
    })
}

/// Deletes this Machine's own rows, and their values, of the Projects and
/// Workspaces it no longer has. Shared rows stay.
async fn sweep(shared: &Shared) {
    let Ok(rows) = all(shared) else { return };
    let gone: Vec<(Place, String)> = {
        let records = shared.state.records();
        rows.into_iter()
            .filter(|row| match row.place {
                Place::Own(SecretScope::Repository(project)) => {
                    !records.projects.contains_key(&project)
                }
                Place::Own(SecretScope::Workspace(workspace)) => {
                    !records.workspaces.contains_key(&workspace)
                }
                Place::Own(SecretScope::App) | Place::SharedApp | Place::SharedOrigin(_) => false,
            })
            .map(|row| (row.place, row.name))
            .collect()
    };
    for (place, name) in gone {
        let removed = shared
            .integrations
            .keyring
            .delete_and_commit(&place.key(&name), &format!("Secret {name}"), || {
                commit(shared, |sql| remove(sql, &place, &name))
            })
            .await;
        if removed.is_ok() {
            tracing::info!(
                name = name.as_str(),
                "a gone scope's Secret row was removed"
            );
        }
    }
}
