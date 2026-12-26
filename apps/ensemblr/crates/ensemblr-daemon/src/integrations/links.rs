//! Issue links picked in the app: which Linear teams and projects and which
//! Kaneo projects a repository takes issues from (ADR 0276).
//!
//! A pick is the repository's: it is filed under the checkout's normalised
//! `origin`, so two clones share it, and only a repository with no usable one
//! has it under its Project's id. It wins over what the checkout's
//! `settings.toml` names, which nothing here writes. In a Fleet a pick under
//! an `origin` is a shared item, one per tracker, ordered and deleted as an
//! account is; a list is never merged with another.
//!
//! `Fleet::items` is held over every write, as over any shared item's.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::ProjectId;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::{IssueLink, LinkTracker, file_links};
use ensemblr_core::settings::RepoSettings;
use ensemblr_protocol::{Failure, Response};
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use crate::fleet::items::{self, Change};
use crate::integrations::{feed, trackers};
use crate::settings;
use crate::shared::Shared;
use crate::store::StoreError;

/// Where a pick is filed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Place {
    /// Under a repository's normalised `origin`.
    Origin(String),
    /// Under a Project's id: its checkout has no usable `origin`.
    Project(ProjectId),
}

impl Place {
    /// Where the picks of `project`, whose checkout is at `root`, belong.
    fn of(project: ProjectId, root: &Path) -> Self {
        crate::projects::origin_key_of(root).map_or(Self::Project(project), Self::Origin)
    }

    /// The place as `issue_links` keeps it: its `scope` and `scope_id`.
    fn columns(&self) -> (&'static str, String) {
        match self {
            Self::Origin(origin) => ("origin", origin.clone()),
            Self::Project(project) => ("project", project.to_string()),
        }
    }

    /// What the Fleet calls the pick for `tracker` here; `None` under a
    /// Project's id, which is never shared.
    fn item(&self, tracker: LinkTracker) -> Option<ItemKey> {
        match self {
            Self::Origin(origin) => Some(ItemKey::IssueLinks {
                origin: origin.clone(),
                tracker,
            }),
            Self::Project(_) => None,
        }
    }
}

/// One repository's links in effect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Links {
    /// Linear's teams and projects.
    pub(crate) linear: Vec<IssueLink>,
    /// Kaneo's projects.
    pub(crate) kaneo: Vec<IssueLink>,
}

/// What was picked for one repository; `None` where nothing was, which an
/// empty list is not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Picked {
    /// For Linear.
    pub(crate) linear: Option<Vec<IssueLink>>,
    /// For Kaneo.
    pub(crate) kaneo: Option<Vec<IssueLink>>,
}

/// Every pick on this Machine, by scope, scope id and tracker, read once for
/// as many Projects as are asked about.
#[derive(Debug, Default)]
pub(crate) struct Picks(HashMap<(String, String, LinkTracker), Vec<IssueLink>>);

impl Picks {
    /// Reads the picks of `shared`. A failure is logged and reads as none.
    pub(crate) fn read(shared: &Shared) -> Self {
        let read = shared.state.store().read(|sql| {
            let mut statement =
                sql.prepare("SELECT scope, scope_id, tracker, links FROM issue_links")?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?;
            let mut picks = HashMap::new();
            for row in rows {
                let (scope, id, tracker, links) = row?;
                picks.insert((scope, id, tracker_of(&tracker)?), decode(&links)?);
            }
            Ok(picks)
        });
        Self(read.unwrap_or_else(|error| {
            tracing::warn!(%error, "the picked Issue links couldn't be read");
            HashMap::new()
        }))
    }

    /// What was picked for `project`, whose checkout is at `root`. A pick made
    /// before the repository had an `origin` counts until [`settle`] has moved
    /// it, unless the `origin` has one.
    pub(crate) fn of(&self, project: ProjectId, root: &Path) -> Picked {
        if self.0.is_empty() {
            return Picked::default();
        }
        let places = [Place::of(project, root), Place::Project(project)].map(|at| at.columns());
        let pick = |tracker: LinkTracker| {
            places.iter().find_map(|(scope, id)| {
                self.0
                    .get(&((*scope).to_owned(), id.clone(), tracker))
                    .cloned()
            })
        };
        Picked {
            linear: pick(LinkTracker::Linear),
            kaneo: pick(LinkTracker::Kaneo),
        }
    }

    /// The links in effect for `project`, whose checkout is at `root` and
    /// whose committed settings are `committed`: a pick, else the file's.
    pub(crate) fn over(&self, project: ProjectId, root: &Path, committed: &RepoSettings) -> Links {
        let picked = self.of(project, root);
        let file = file(committed);
        Links {
            linear: picked.linear.unwrap_or(file.linear),
            kaneo: picked.kaneo.unwrap_or(file.kaneo),
        }
    }
}

/// The links the committed settings `committed` name.
pub(crate) fn file(committed: &RepoSettings) -> Links {
    Links {
        linear: file_links(committed.linear_teams.as_deref().unwrap_or_default()),
        kaneo: file_links(&committed.kaneo_projects),
    }
}

/// The links in effect for `project` of `shared`, whose checkout is at `root`.
pub(crate) fn in_effect(shared: &Shared, project: ProjectId, root: &Path) -> Links {
    Picks::read(shared).over(project, root, &settings::read(root).settings)
}

/// The links in effect for every Project of `shared`, each settings file read
/// once and outside the records' lock.
pub(crate) fn all(shared: &Shared) -> Vec<(ProjectId, Links)> {
    let roots: Vec<_> = shared
        .state
        .records()
        .projects
        .values()
        .map(|entry| (entry.project.id, entry.place.path.clone()))
        .collect();
    let picks = Picks::read(shared);
    roots
        .into_iter()
        .map(|(project, root)| {
            let committed = settings::read(&root).settings;
            (project, picks.over(project, &root, &committed))
        })
        .collect()
}

/// The tracker `issue_links` files as `text`.
///
/// # Errors
///
/// For any other text.
fn tracker_of(text: &str) -> Result<LinkTracker, StoreError> {
    LinkTracker::ALL
        .into_iter()
        .find(|tracker| tracker.as_str() == text)
        .ok_or_else(|| StoreError::Encode("unknown tracker of Issue links".into()))
}

/// The list `issue_links` keeps as `text`.
///
/// # Errors
///
/// When it isn't one.
fn decode(text: &str) -> Result<Vec<IssueLink>, StoreError> {
    serde_json::from_str(text).map_err(|error| StoreError::Encode(error.to_string()))
}

/// The pick for `tracker` at `place` and when it was made, read from `sql`.
///
/// # Errors
///
/// When the table can't be read.
fn find(
    sql: &Connection,
    place: &Place,
    tracker: LinkTracker,
) -> Result<Option<(Vec<IssueLink>, i64)>, StoreError> {
    let (scope, id) = place.columns();
    sql.query_row(
        "SELECT links, picked_at FROM issue_links \
         WHERE scope = ?1 AND scope_id = ?2 AND tracker = ?3",
        params![scope, id, tracker.as_str()],
        |row| Ok((row.get::<_, String>(0)?, row.get(1)?)),
    )
    .optional()?
    .map(|(links, at)| Ok((decode(&links)?, at)))
    .transpose()
}

/// Files `links`, picked at `picked_at`, for `tracker` at `place`.
///
/// # Errors
///
/// When the table can't be written.
fn upsert(
    sql: &Transaction<'_>,
    place: &Place,
    tracker: LinkTracker,
    links: &[IssueLink],
    picked_at: i64,
) -> Result<(), StoreError> {
    let (scope, id) = place.columns();
    let links =
        serde_json::to_string(links).map_err(|error| StoreError::Encode(error.to_string()))?;
    sql.execute(
        "INSERT INTO issue_links (scope, scope_id, tracker, links, picked_at) \
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (scope, scope_id, tracker) \
         DO UPDATE SET links = excluded.links, picked_at = excluded.picked_at",
        params![scope, id, tracker.as_str(), links, picked_at],
    )?;
    Ok(())
}

/// Removes the pick for `tracker` at `place`.
///
/// # Errors
///
/// When the table can't be written.
fn remove(sql: &Transaction<'_>, place: &Place, tracker: LinkTracker) -> Result<(), StoreError> {
    let (scope, id) = place.columns();
    sql.execute(
        "DELETE FROM issue_links WHERE scope = ?1 AND scope_id = ?2 AND tracker = ?3",
        params![scope, id, tracker.as_str()],
    )?;
    Ok(())
}

/// Removes in `sql` what was picked for `project` under its own id, as
/// forgetting the Project does. A pick under an `origin` stays for the next
/// clone.
///
/// # Errors
///
/// When the table can't be written.
pub(crate) fn drop_project(sql: &Transaction<'_>, project: ProjectId) -> Result<(), StoreError> {
    LinkTracker::ALL
        .into_iter()
        .try_for_each(|tracker| remove(sql, &Place::Project(project), tracker))
}

/// The pick the shared item `key` names, read from `sql`; `None` when there is
/// none, or `key` names another kind of item.
///
/// # Errors
///
/// When the table can't be read.
pub(crate) fn shared_pick(
    sql: &Connection,
    key: &ItemKey,
) -> Result<Option<Vec<IssueLink>>, StoreError> {
    let ItemKey::IssueLinks { origin, tracker } = key else {
        return Ok(None);
    };
    Ok(find(sql, &Place::Origin(origin.clone()), *tracker)?.map(|(links, _)| links))
}

/// Writes in `sql` what the shared item `key` holds: `links` picked at
/// `picked_at`, or with `None` no pick any more. Any other kind of item writes
/// nothing.
///
/// # Errors
///
/// When the table can't be written.
pub(crate) fn write_shared(
    sql: &Transaction<'_>,
    key: &ItemKey,
    links: Option<&[IssueLink]>,
    picked_at: i64,
) -> Result<(), StoreError> {
    let ItemKey::IssueLinks { origin, tracker } = key else {
        return Ok(());
    };
    let place = Place::Origin(origin.clone());
    match links {
        Some(links) => upsert(sql, &place, *tracker, links, picked_at),
        None => remove(sql, &place, *tracker),
    }
}

/// Every pick of `shared` filed under an `origin`, as the Fleet names it, and
/// when it was made.
///
/// # Errors
///
/// When the table can't be read.
pub(crate) fn shareable(shared: &Shared) -> Result<Vec<(ItemKey, i64)>, StoreError> {
    shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT scope_id, tracker, picked_at FROM issue_links WHERE scope = 'origin'",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get(2)?,
            ))
        })?;
        rows.map(|row| {
            let (origin, tracker, at) = row?;
            let tracker = tracker_of(&tracker)?;
            Ok((ItemKey::IssueLinks { origin, tracker }, at))
        })
        .collect()
    })
}

/// Moves each pick filed under a Project's id to the `origin` its checkout has
/// got since, as this Machine `me`; `None` outside a Fleet. A pick already
/// there wins and the Project's own is dropped. One that finds the tombstone of
/// an older pick is stamped after it, so the tombstone doesn't delete it. The
/// caller holds the items lock.
///
/// # Errors
///
/// When the tables can't be read or written.
pub(crate) fn settle(shared: &Shared, me: Option<MachineKey>) -> Result<(), StoreError> {
    let waiting: Vec<String> = shared.state.store().read(|sql| {
        let mut statement =
            sql.prepare("SELECT DISTINCT scope_id FROM issue_links WHERE scope = 'project'")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    })?;
    let roots: Vec<_> = {
        let records = shared.state.records();
        waiting
            .iter()
            .filter_map(|id| id.parse().ok())
            .filter_map(|id: ProjectId| Some((id, records.projects.get(&id)?.place.path.clone())))
            .collect()
    };
    for (project, root) in roots {
        let to = Place::of(project, &root);
        if matches!(to, Place::Origin(_)) {
            shared
                .state
                .store()
                .local(|sql| move_picks(sql, &Place::Project(project), &to, me))?;
        }
    }
    Ok(())
}

/// Moves the picks at `from` to `to` in `sql` as [`settle`] says, stamping as
/// `me` over a tombstone.
///
/// # Errors
///
/// When the tables can't be read or written.
fn move_picks(
    sql: &Transaction<'_>,
    from: &Place,
    to: &Place,
    me: Option<MachineKey>,
) -> Result<(), StoreError> {
    for tracker in LinkTracker::ALL {
        let Some((links, picked_at)) = find(sql, from, tracker)? else {
            continue;
        };
        remove(sql, from, tracker)?;
        if find(sql, to, tracker)?.is_some() {
            continue;
        }
        upsert(sql, to, tracker, &links, picked_at)?;
        if let Some(key) = to.item(tracker)
            && items::stamped(sql, &key)?
        {
            Change {
                key,
                me,
                deleted: false,
                fresh: picked_at,
                existing: false,
            }
            .record(sql, None)?;
        }
    }
    Ok(())
}

/// Makes `links` what `project` of `shared` takes issues of `tracker` from,
/// or with `None` drops the pick, so that its `settings.toml` is in effect
/// again; with no pick to drop that changes nothing. The Fleet and the apps are
/// told.
///
/// # Errors
///
/// `unknown_project`, `invalid_request` for a list `tracker` can't keep
/// ([`LinkTracker::accepts`]), or `internal`.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    project: ProjectId,
    tracker: LinkTracker,
    links: Option<Vec<IssueLink>>,
) -> Result<Response, Failure> {
    if links.as_ref().is_some_and(|links| !tracker.accepts(links)) {
        return Err(Failure::InvalidRequest {
            field: "links".to_owned(),
        });
    }
    let root = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())
        .ok_or(Failure::UnknownProject { project })?;
    let turn = shared.fleet.items.lock().await;
    let me = items::me(shared);
    settle(shared, me)
        .and_then(|()| {
            let place = Place::of(project, &root);
            let picked_at = trackers::now_ms();
            shared
                .state
                .store()
                .local(|sql| pick(sql, &place, tracker, links.as_deref(), me, picked_at))
        })
        .map_err(|error| {
            tracing::warn!(%error, "the picked Issue links couldn't be written");
            Failure::Internal
        })?;
    drop(turn);
    crate::fleet::share_soon(shared);
    feed::changed(shared);
    trackers::changed(shared);
    Ok(Response::Done)
}

/// Files `links` for `tracker` at `place` in `sql`, or removes the pick with
/// `None`, and stamps the change as `me` at `picked_at` where it is shared.
///
/// # Errors
///
/// When the tables can't be read or written.
fn pick(
    sql: &Transaction<'_>,
    place: &Place,
    tracker: LinkTracker,
    links: Option<&[IssueLink]>,
    me: Option<MachineKey>,
    picked_at: i64,
) -> Result<(), StoreError> {
    let existing = find(sql, place, tracker)?.is_some();
    match links {
        Some(links) => upsert(sql, place, tracker, links, picked_at)?,
        None if existing => remove(sql, place, tracker)?,
        None => return Ok(()),
    }
    let Some(key) = place.item(tracker) else {
        return Ok(());
    };
    Change {
        key,
        me,
        deleted: links.is_none(),
        fresh: picked_at,
        existing,
    }
    .record(sql, None)
}
