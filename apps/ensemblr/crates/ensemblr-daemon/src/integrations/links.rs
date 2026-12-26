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
//! A pick made before its repository had an `origin` counts as that `origin`'s
//! from the moment it has one, unless the `origin` has a pick already, and
//! [`settle`] files it there. A pick that can't be read isn't taken for no
//! pick: its repository takes no issue of that tracker, and nothing is written
//! over it.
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
use ensemblr_protocol::settings::{IssueLinksView, SeenLinks, TrackerLinks};
use ensemblr_protocol::{Failure, IntegrationsFailure, Response};
use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params};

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

    /// The place `issue_links` files as `scope` and `id`; `None` when that
    /// names none.
    fn filed(scope: &str, id: &str) -> Option<Self> {
        match scope {
            "origin" => Some(Self::Origin(id.to_owned())),
            "project" => id.parse().ok().map(Self::Project),
            _ => None,
        }
    }

    /// The `origin` it is under, if it is under one.
    fn origin(&self) -> Option<&str> {
        match self {
            Self::Origin(origin) => Some(origin),
            Self::Project(_) => None,
        }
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

/// One repository's links in effect; `None` for a tracker whose pick can't be
/// read, of which it then takes no issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Links {
    /// Linear's teams and projects.
    pub(crate) linear: Option<Vec<IssueLink>>,
    /// Kaneo's projects.
    pub(crate) kaneo: Option<Vec<IssueLink>>,
}

/// What was picked for one tracker of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    /// Nothing, which an empty list is not.
    Nothing,
    /// This list.
    Links(Vec<IssueLink>),
    /// Something that can't be read.
    Unreadable,
}

impl Pick {
    /// The pick `issue_links` keeps as `text`; `None` for one that isn't text.
    fn kept(text: Option<&str>) -> Self {
        text.and_then(|text| serde_json::from_str(text).ok())
            .map_or(Self::Unreadable, Self::Links)
    }

    /// The list in effect over the settings file's `file`; `None` when the pick
    /// can't be read.
    fn over(self, file: Vec<IssueLink>) -> Option<Vec<IssueLink>> {
        match self {
            Self::Nothing => Some(file),
            Self::Links(links) => Some(links),
            Self::Unreadable => None,
        }
    }

    /// The pick beside the settings file's `file`, as Settings shows both.
    fn beside(self, file: Vec<IssueLink>) -> TrackerLinks {
        TrackerLinks {
            unreadable: self == Self::Unreadable,
            picked: match self {
                Self::Links(links) => Some(links),
                Self::Nothing | Self::Unreadable => None,
            },
            file,
        }
    }
}

/// Every pick on this Machine, by where it counts and its tracker, read once
/// for as many Projects as are asked about; `None` when the table can't be
/// read, and then no pick is known.
#[derive(Debug)]
pub(crate) struct Picks(Option<HashMap<(Place, LinkTracker), Pick>>);

impl Picks {
    /// Reads the picks of `shared`. A row that can't be read is logged and
    /// hides no other. One waiting under the id of a Project whose checkout has
    /// an `origin` by now is where [`settle`] will move it.
    pub(crate) fn read(shared: &Shared) -> Self {
        let read = shared.state.store().read(|sql| {
            let mut statement = sql.prepare(&format!(
                "SELECT scope, scope_id, tracker, links FROM issue_links \
                 ORDER BY scope = 'project', {OLDER_LAST}"
            ))?;
            let rows = statement.query_map([], |row| {
                Ok((
                    filed(row),
                    Pick::kept(row.get::<_, String>(3).ok().as_deref()),
                ))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        });
        let rows = match read {
            Ok(rows) => rows,
            Err(error) => {
                tracing::warn!(%error, "the picked Issue links couldn't be read");
                return Self(None);
            }
        };
        let mut picks = HashMap::new();
        for (filed, pick) in rows {
            let Some((place, tracker)) = filed else {
                tracing::warn!("a row of picked Issue links names no repository or tracker");
                continue;
            };
            if pick == Pick::Unreadable {
                tracing::warn!(?place, ?tracker, "a pick of Issue links couldn't be read");
            }
            let place = match &place {
                Place::Project(project) => settled_place(shared, *project).unwrap_or(place),
                Place::Origin(_) => place,
            };
            picks.entry((place, tracker)).or_insert(pick);
        }
        Self(Some(picks))
    }

    /// What was picked at `place` for `tracker`.
    fn at(&self, place: &Place, tracker: LinkTracker) -> Pick {
        self.0.as_ref().map_or(Pick::Unreadable, |picks| {
            picks
                .get(&(place.clone(), tracker))
                .cloned()
                .unwrap_or(Pick::Nothing)
        })
    }

    /// What Settings shows for `project`, whose checkout is at `root` and whose
    /// committed settings are `committed`.
    pub(crate) fn view(
        &self,
        project: ProjectId,
        root: &Path,
        committed: &RepoSettings,
    ) -> IssueLinksView {
        let place = Place::of(project, root);
        let links = |tracker| {
            self.at(&place, tracker)
                .beside(named_by(committed, tracker))
        };
        IssueLinksView {
            linear: links(LinkTracker::Linear),
            kaneo: links(LinkTracker::Kaneo),
            origin: place.origin().map(str::to_owned),
        }
    }

    /// The links in effect for `project`, whose checkout is at `root` and
    /// whose committed settings are `committed`: a pick, else the file's.
    pub(crate) fn over(&self, project: ProjectId, root: &Path, committed: &RepoSettings) -> Links {
        let place = match &self.0 {
            Some(picks) if picks.is_empty() => Place::Project(project),
            _ => Place::of(project, root),
        };
        let links = |tracker| self.at(&place, tracker).over(named_by(committed, tracker));
        Links {
            linear: links(LinkTracker::Linear),
            kaneo: links(LinkTracker::Kaneo),
        }
    }
}

/// The order in which picks waiting for one `origin` are moved there, the first
/// one staying: the last made, then any fixed order.
const OLDER_LAST: &str = "picked_at DESC, scope_id";

/// Where `row`, whose first columns are `scope`, `scope_id` and `tracker`,
/// files its pick, and for which tracker; `None` when they name neither.
fn filed(row: &Row<'_>) -> Option<(Place, LinkTracker)> {
    let text = |at: usize| row.get::<_, String>(at).ok();
    Some((Place::filed(&text(0)?, &text(1)?)?, tracker_of(&text(2)?)?))
}

/// The `origin` the checkout of `project` in `shared` has, as a place; `None`
/// when it has no usable one or the Project is gone.
fn settled_place(shared: &Shared, project: ProjectId) -> Option<Place> {
    let root = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())?;
    Some(Place::of(project, &root)).filter(|place| place.origin().is_some())
}

/// The links for `tracker` the committed settings `committed` name.
fn named_by(committed: &RepoSettings, tracker: LinkTracker) -> Vec<IssueLink> {
    match tracker {
        LinkTracker::Linear => file_links(committed.linear_teams.as_deref().unwrap_or_default()),
        LinkTracker::Kaneo => file_links(&committed.kaneo_projects),
    }
}

/// The links for `tracker` in effect for `project` of `shared`, whose checkout
/// is at `root`.
///
/// # Errors
///
/// `issue_links_unreadable` when there is a pick that can't be read.
pub(crate) fn in_effect(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    tracker: LinkTracker,
) -> Result<Vec<IssueLink>, Failure> {
    let links = Picks::read(shared).over(project, root, &settings::read(root).settings);
    match tracker {
        LinkTracker::Linear => links.linear,
        LinkTracker::Kaneo => links.kaneo,
    }
    .ok_or(UNREADABLE)
}

/// The refusal of what needs a pick that can't be read.
const UNREADABLE: Failure = Failure::Integrations(IntegrationsFailure::IssueLinksUnreadable);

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

/// The tracker `issue_links` files as `text`; `None` for any other text.
fn tracker_of(text: &str) -> Option<LinkTracker> {
    LinkTracker::ALL
        .into_iter()
        .find(|tracker| tracker.as_str() == text)
}

/// The pick for `tracker` at `place`, read from `sql`.
///
/// # Errors
///
/// When the table can't be read.
fn find(sql: &Connection, place: &Place, tracker: LinkTracker) -> Result<Pick, StoreError> {
    let (scope, id) = place.columns();
    let found = sql
        .query_row(
            "SELECT links FROM issue_links \
             WHERE scope = ?1 AND scope_id = ?2 AND tracker = ?3",
            params![scope, id, tracker.as_str()],
            |row| Ok(Pick::kept(row.get::<_, String>(0).ok().as_deref())),
        )
        .optional()?;
    Ok(found.unwrap_or(Pick::Nothing))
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
/// When the table or the pick can't be read.
pub(crate) fn shared_pick(
    sql: &Connection,
    key: &ItemKey,
) -> Result<Option<Vec<IssueLink>>, StoreError> {
    let ItemKey::IssueLinks { origin, tracker } = key else {
        return Ok(None);
    };
    match find(sql, &Place::Origin(origin.clone()), *tracker)? {
        Pick::Nothing => Ok(None),
        Pick::Links(links) => Ok(Some(links)),
        Pick::Unreadable => Err(StoreError::Encode("unreadable Issue links".into())),
    }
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
/// when it was made. A row that names no tracker is left out.
///
/// # Errors
///
/// When the table can't be read.
pub(crate) fn shareable(shared: &Shared) -> Result<Vec<(ItemKey, i64)>, StoreError> {
    shared.state.store().read(|sql| {
        let mut statement = sql.prepare(
            "SELECT scope, scope_id, tracker, picked_at FROM issue_links WHERE scope = 'origin'",
        )?;
        let rows = statement.query_map([], |row| Ok((filed(row), row.get(3)?)))?;
        let rows = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(filed, at)| {
                let (place, tracker) = filed?;
                Some((place.item(tracker)?, at))
            })
            .collect())
    })
}

/// The picks of `shared` under the ids of Projects whose checkouts have an
/// `origin` by now, each with that `origin`, in the order they move.
///
/// # Errors
///
/// When the table can't be read.
fn waiting(shared: &Shared) -> Result<Vec<(Place, Place, LinkTracker)>, StoreError> {
    let filed = shared.state.store().read(|sql| {
        let mut statement = sql.prepare(&format!(
            "SELECT scope, scope_id, tracker FROM issue_links \
             WHERE scope = 'project' ORDER BY {OLDER_LAST}"
        ))?;
        let rows = statement.query_map([], |row| Ok(filed(row)))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })?;
    Ok(filed
        .into_iter()
        .flatten()
        .filter_map(|(from, tracker)| {
            let Place::Project(project) = from else {
                return None;
            };
            Some((from, settled_place(shared, project)?, tracker))
        })
        .collect())
}

/// Moves each pick filed under a Project's id to the `origin` its checkout has
/// got since, as this Machine `me`; `None` outside a Fleet. A pick already
/// there wins and the Project's own is dropped. One that finds the tombstone of
/// an older pick is stamped after it, so the tombstone doesn't delete it. The
/// caller holds the items lock. Returns whether there was one to move.
///
/// # Errors
///
/// When the tables can't be read or written.
pub(crate) fn settle(shared: &Shared, me: Option<MachineKey>) -> Result<bool, StoreError> {
    let waiting = waiting(shared)?;
    if waiting.is_empty() {
        return Ok(false);
    }
    shared.state.store().local(|sql| {
        waiting
            .iter()
            .try_for_each(|(from, to, tracker)| move_pick(sql, from, to, *tracker, me))
    })?;
    Ok(true)
}

/// [`settle`]s the picks of `shared` whose repositories have an `origin` by
/// now, and tells the Fleet and the apps when there was one: a Project cloned
/// from the same `origin` takes other issues from then on. A failure is logged,
/// and the next call tries again.
pub(crate) async fn settle_known(shared: &Arc<Shared>) {
    if waiting(shared).is_ok_and(|waiting| waiting.is_empty()) {
        return;
    }
    let settled = {
        let _items = shared.fleet.items.lock().await;
        settle(shared, items::me(shared))
    };
    match settled {
        Ok(true) => {
            crate::fleet::share_soon(shared);
            changed(shared);
        }
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, "the picked Issue links couldn't be moved"),
    }
}

/// Notes in `shared` that a checkout's git configuration changed: when a pick
/// waits for the `origin` that may have come with it, the Backlog's task
/// settles it.
pub(crate) fn origin_changed(shared: &Shared) {
    if waiting(shared).is_ok_and(|waiting| !waiting.is_empty()) {
        trackers::changed(shared);
    }
}

/// Moves the pick for `tracker` at `from` to `to` in `sql` as [`settle`] says,
/// unread, stamping as `me` over a tombstone.
///
/// # Errors
///
/// When the tables can't be read or written.
fn move_pick(
    sql: &Transaction<'_>,
    from: &Place,
    to: &Place,
    tracker: LinkTracker,
    me: Option<MachineKey>,
) -> Result<(), StoreError> {
    let ((from_scope, from_id), (to_scope, to_id)) = (from.columns(), to.columns());
    let moved: Option<i64> = sql
        .query_row(
            "INSERT INTO issue_links (scope, scope_id, tracker, links, picked_at) \
             SELECT ?1, ?2, tracker, links, picked_at FROM issue_links \
             WHERE scope = ?3 AND scope_id = ?4 AND tracker = ?5 \
             ON CONFLICT DO NOTHING RETURNING picked_at",
            params![to_scope, to_id, from_scope, from_id, tracker.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    remove(sql, from, tracker)?;
    let (Some(fresh), Some(key)) = (moved, to.item(tracker)) else {
        return Ok(());
    };
    if !items::stamped(sql, &key)? {
        return Ok(());
    }
    Change {
        key,
        me,
        deleted: false,
        fresh,
        existing: false,
    }
    .record(sql, None)
}

/// Tells the apps of `shared` that the links in effect may have changed, and
/// has Setup look at the Kaneo projects they name again.
pub(crate) fn changed(shared: &Arc<Shared>) {
    feed::changed(shared);
    trackers::changed(shared);
    crate::setup::kaneo_links_changed(shared);
}

/// Makes `links` what `project` of `shared` takes issues of `tracker` from,
/// or with `None` drops the pick, so that its `settings.toml` is in effect
/// again; with no pick to drop that changes nothing. The Fleet and the apps are
/// told. `seen` is the list the change was made from: it has to be the one
/// there still.
///
/// # Errors
///
/// `unknown_project`, `invalid_request` for a list `tracker` can't keep
/// ([`LinkTracker::accepts`]), `issue_links_changed` when `seen` is another
/// repository's or an older list, `issue_links_unreadable`, or `internal`.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    project: ProjectId,
    tracker: LinkTracker,
    seen: SeenLinks,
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
    settle_known(shared).await;
    let turn = shared.fleet.items.lock().await;
    let place = Place::of(project, &root);
    let there = shared
        .state
        .store()
        .read(|sql| find(sql, &place, tracker))
        .map_err(|error| refused(&error))?;
    if there == Pick::Unreadable {
        return Err(UNREADABLE);
    }
    let now = there.beside(named_by(&settings::read(&root).settings, tracker));
    if !still_there(&seen, place.origin(), &now) {
        return Err(Failure::Integrations(
            IntegrationsFailure::IssueLinksChanged,
        ));
    }
    let (me, picked_at) = (items::me(shared), trackers::now_ms());
    shared
        .state
        .store()
        .local(|sql| pick(sql, &place, tracker, links.as_deref(), me, picked_at))
        .map_err(|error| refused(&error))?;
    drop(turn);
    crate::fleet::share_soon(shared);
    changed(shared);
    Ok(Response::Done)
}

/// The list Settings shows for `tracker` of `project` in `shared`, for a test's
/// change to be made from.
#[cfg(test)]
pub(crate) fn seen(shared: &Shared, project: ProjectId, tracker: LinkTracker) -> SeenLinks {
    let root = shared.state.records().projects[&project].place.path.clone();
    Picks::read(shared)
        .view(project, &root, &settings::read(&root).settings)
        .seen(tracker)
}

/// The failure of a change whose tables refused it with `error`, which is
/// logged.
fn refused(error: &StoreError) -> Failure {
    tracing::warn!(%error, "the picked Issue links couldn't be written");
    Failure::Internal
}

/// Whether the list `seen` is still the one in effect: `now`'s, under `origin`.
/// The settings file's list counts only while nothing is picked over it.
fn still_there(seen: &SeenLinks, origin: Option<&str>, now: &TrackerLinks) -> bool {
    seen.origin.as_deref() == origin
        && seen.links.picked == now.picked
        && (now.picked.is_some() || seen.links.file == now.file)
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
    let existing = find(sql, place, tracker)? != Pick::Nothing;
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
