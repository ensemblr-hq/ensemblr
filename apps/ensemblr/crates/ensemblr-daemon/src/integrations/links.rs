//! Issue links picked in the app: which Linear teams and projects and which
//! Kaneo projects a repository takes issues from (ADR 0278).
//!
//! A pick is a row, filed under the checkout's normalised `origin` as it is
//! when the user picks, so two clones share it, or under the Project's id when
//! it has no usable one. It never moves. Reading takes the `origin`'s row, else
//! the Project's own, else what the checkout's `settings.toml` names, which
//! nothing here writes. Following that file is a pick too, with no list in it,
//! so an older one can't come back behind it.
//!
//! In a Fleet a pick under an `origin` is a shared item, one per tracker,
//! ordered as an account is; a list is never merged with another. A pick that
//! can't be read isn't taken for no pick: its repository takes no issue of that
//! tracker until the user follows the file.
//!
//! `Fleet::items` is held over every write, as over any shared item's.

pub(crate) mod view;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::{
    IssueLink, LinkChange, LinkTracker, PickedLinks, file_links, linear_file_links,
};
use ensemblr_core::settings::{Parsed, RepoSettings};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{Failure, IntegrationsFailure, ItemValue, Response};
use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params};

use crate::fleet::items::{self, Change};
use crate::integrations::{feed, trackers};
use crate::settings;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;

/// Where a pick is filed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Place {
    /// Under a repository's normalised `origin`.
    Origin(String),
    /// Under a Project's id: its checkout had no usable `origin`.
    Project(ProjectId),
}

impl Place {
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

/// What the user picked for one tracker of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    /// To follow the settings file.
    FollowFile,
    /// This list; an empty one takes every issue on the Backlog and none for
    /// issue pickup.
    Links(Vec<IssueLink>),
    /// Something that can't be read.
    Unreadable,
}

impl Pick {
    /// The pick in the `links` column of `row`, which is column `at`.
    fn of(row: &Row<'_>, at: usize) -> Self {
        match row.get::<_, Option<String>>(at) {
            Ok(None) => Self::FollowFile,
            Ok(Some(text)) => serde_json::from_str(&text).map_or(Self::Unreadable, Self::Links),
            Err(_) => Self::Unreadable,
        }
    }

    /// Its list; `None` for one that follows the file or can't be read.
    fn links(&self) -> Option<&[IssueLink]> {
        match self {
            Self::Links(links) => Some(links),
            Self::FollowFile | Self::Unreadable => None,
        }
    }
}

/// The pick in effect for one tracker of a Project.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    /// It; `None` with no pick, when the settings file is in effect.
    pick: Option<Pick>,
    /// It is a list from before the repository had its `origin`, which no other
    /// clone has.
    this_clone: bool,
}

impl Found {
    /// The links in effect over the settings file's `file`; `None` when the pick
    /// can't be read.
    fn over(self, file: Vec<IssueLink>) -> Option<Vec<IssueLink>> {
        match self.pick {
            None | Some(Pick::FollowFile) => Some(file),
            Some(Pick::Links(links)) => Some(links),
            Some(Pick::Unreadable) => None,
        }
    }
}

/// Every pick on this Machine, by where it is filed and its tracker; `None`
/// when the table can't be read, and then no pick is known.
#[derive(Debug)]
struct Picks(Option<HashMap<(Place, LinkTracker), Pick>>);

impl Picks {
    /// Reads the picks of `shared`; a table that can't be read is logged.
    fn read(shared: &Shared) -> Self {
        let read = shared.state.store().read(Self::read_in);
        read.unwrap_or_else(|error| {
            tracing::warn!(%error, "the picked Issue links couldn't be read");
            Self(None)
        })
    }

    /// Reads every pick in `sql`. A row that can't be read is logged and hides no
    /// other.
    ///
    /// # Errors
    ///
    /// When the table can't be read.
    fn read_in(sql: &Connection) -> Result<Self, StoreError> {
        let mut statement =
            sql.prepare("SELECT scope, scope_id, tracker, links FROM issue_links")?;
        let rows = statement.query_map([], |row| Ok((filed(row), Pick::of(row, 3))))?;
        let rows = rows.collect::<Result<Vec<_>, _>>()?;
        let mut picks = HashMap::new();
        for (filed, pick) in rows {
            let Some(filed) = filed else {
                tracing::warn!("a row of picked Issue links names no repository or tracker");
                continue;
            };
            if pick == Pick::Unreadable {
                tracing::warn!(?filed, "a pick of Issue links couldn't be read");
            }
            picks.insert(filed, pick);
        }
        Ok(Self(Some(picks)))
    }

    /// The user's picks for `project`, whose repository's `origin` is `origin`,
    /// readable or not: of each tracker whose links in effect aren't the settings
    /// file's.
    fn picked(&self, project: ProjectId, origin: Option<&str>) -> Vec<PickedLinks> {
        LinkTracker::ALL
            .into_iter()
            .filter_map(|tracker| {
                let links = match self.find(project, origin, tracker).pick? {
                    Pick::FollowFile => return None,
                    Pick::Links(links) => Some(links),
                    Pick::Unreadable => None,
                };
                Some(PickedLinks { tracker, links })
            })
            .collect()
    }

    /// The pick in effect for `tracker` of `project`, whose repository's `origin`
    /// is `origin`: that `origin`'s, else the Project's own.
    fn find(&self, project: ProjectId, origin: Option<&str>, tracker: LinkTracker) -> Found {
        let Some(picks) = &self.0 else {
            return Found {
                pick: Some(Pick::Unreadable),
                this_clone: false,
            };
        };
        let shared = origin.and_then(|origin| {
            picks
                .get(&(Place::Origin(origin.to_owned()), tracker))
                .cloned()
        });
        let own = || picks.get(&(Place::Project(project), tracker)).cloned();
        let its_own = shared.is_none();
        let pick = shared.or_else(own);
        Found {
            this_clone: origin.is_some() && its_own && matches!(pick, Some(Pick::Links(_))),
            pick,
        }
    }
}

impl Picks {
    /// The links in effect for `project`, whose repository's `origin` is `origin`,
    /// over what the settings `committed` name.
    fn over(&self, project: ProjectId, origin: Option<&str>, committed: &RepoSettings) -> Links {
        let links = |tracker| {
            self.find(project, origin, tracker)
                .over(named_by(committed, tracker))
        };
        Links {
            linear: links(LinkTracker::Linear),
            kaneo: links(LinkTracker::Kaneo),
            unread: Vec::new(),
        }
    }
}

/// Where `row`, whose first columns are `scope`, `scope_id` and `tracker`,
/// files its pick, and for which tracker; `None` when they name neither.
fn filed(row: &Row<'_>) -> Option<(Place, LinkTracker)> {
    let text = |at: usize| row.get::<_, String>(at).ok();
    let (scope, id, tracker) = (text(0)?, text(1)?, text(2)?);
    let place = match scope.as_str() {
        "origin" => Place::Origin(id),
        "project" => Place::Project(id.parse().ok()?),
        _ => return None,
    };
    let tracker = LinkTracker::ALL
        .into_iter()
        .find(|known| known.as_str() == tracker)?;
    Some((place, tracker))
}

/// The `origin` each Project's checkout had when it was last read, so that a
/// change of one is noticed whoever reads it next.
#[derive(Debug, Default)]
pub(crate) struct Origins {
    /// By Project; `None` for a checkout with no usable one.
    read: Mutex<HashMap<ProjectId, Option<String>>>,
    /// One differed from the last time, and the apps haven't been told.
    moved: AtomicBool,
}

/// The normalised `origin` the checkout of `project` at `root` has now. When it
/// had another the last time `shared` read it, the Backlog is worked out again,
/// and with it whatever else shows links ([`tell_moved`]).
fn origin(shared: &Shared, project: ProjectId, root: &Path) -> Option<String> {
    let now = crate::projects::origin_key_of(root);
    let origins = &shared.integrations.links;
    let before = lock(&origins.read).insert(project, now.clone());
    if before.is_some_and(|before| before != now) {
        origins.moved.store(true, Ordering::Release);
        trackers::changed(shared);
    }
    now
}

/// Reads the `origin` of `workspace`'s repository again, since its refs moved
/// and its git configuration may have.
pub(crate) fn refs_moved(shared: &Shared, workspace: WorkspaceId) {
    let found = {
        let records = shared.state.records();
        records
            .workspaces
            .get(&workspace)
            .and_then(|entry| records.projects.get(&entry.workspace.project))
            .map(|entry| (entry.project.id, entry.place.path.clone()))
    };
    if let Some((project, root)) = found {
        origin(shared, project, &root);
    }
}

/// Tells Settings of `shared` that the links in effect may have changed, if an
/// `origin` was found to have since this last did.
pub(crate) fn tell_moved(shared: &Shared) {
    if shared
        .integrations
        .links
        .moved
        .swap(false, Ordering::AcqRel)
    {
        tell(shared);
    }
}

/// Tells Settings and the automations' subscribers of `shared`, who are shown the
/// links in effect.
fn tell(shared: &Shared) {
    feed::changed(shared);
    crate::automation::view::push_all(shared);
}

/// One repository's links in effect; `None` for a tracker whose pick can't be
/// read, of which it then takes no issue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Links {
    /// Linear's teams and projects.
    pub(crate) linear: Option<Vec<IssueLink>>,
    /// Kaneo's projects.
    pub(crate) kaneo: Option<Vec<IssueLink>>,
    /// The trackers with no pick whose list in the settings file can't be read:
    /// their links are empty, though the file means to name some. Only issue
    /// pickup is told ([`Links::over`]).
    pub(crate) unread: Vec<LinkTracker>,
}

impl Links {
    /// The links in effect where `picked` are what the user picked in the app,
    /// over what the settings `committed` name: issue pickup goes by the file as
    /// last verified, not by the checkout's (ADR 0275). `unread` are the trackers
    /// whose list in that file can't be read.
    pub(crate) fn over(
        picked: &[PickedLinks],
        committed: &RepoSettings,
        unread: &[LinkTracker],
    ) -> Self {
        let pick = |tracker| picked.iter().find(|picked| picked.tracker == tracker);
        let links = |tracker| {
            pick(tracker).map_or_else(
                || Some(named_by(committed, tracker)),
                |picked| picked.links.clone(),
            )
        };
        Self {
            linear: links(LinkTracker::Linear),
            kaneo: links(LinkTracker::Kaneo),
            unread: unread
                .iter()
                .copied()
                .filter(|tracker| pick(*tracker).is_none())
                .collect(),
        }
    }

    /// Whether the repository uses `tracker`: it names something there, or has a
    /// list or a pick for it that can't be read.
    pub(crate) fn uses(&self, tracker: LinkTracker) -> bool {
        let links = match tracker {
            LinkTracker::Linear => &self.linear,
            LinkTracker::Kaneo => &self.kaneo,
        };
        self.unread.contains(&tracker) || links.as_ref().is_none_or(|links| !links.is_empty())
    }

    /// These, one entry a tracker.
    pub(crate) fn by_tracker(self) -> Vec<PickedLinks> {
        [
            (LinkTracker::Linear, self.linear),
            (LinkTracker::Kaneo, self.kaneo),
        ]
        .into_iter()
        .map(|(tracker, links)| PickedLinks { tracker, links })
        .collect()
    }
}

/// The links for `tracker` the committed settings `committed` name.
fn named_by(committed: &RepoSettings, tracker: LinkTracker) -> Vec<IssueLink> {
    match tracker {
        LinkTracker::Linear => linear_file_links(
            committed.linear_teams.as_deref().unwrap_or_default(),
            committed.linear_projects.as_deref().unwrap_or_default(),
        ),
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
    let origin = origin(shared, project, root);
    Picks::read(shared)
        .find(project, origin.as_deref(), tracker)
        .over(named_by(&settings::read(root).settings, tracker))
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
            let origin = origin(shared, project, &root);
            let committed = settings::read(&root).settings;
            let links = picks.over(project, origin.as_deref(), &committed);
            (project, links)
        })
        .collect()
}

/// The user's picks for `project` of `shared`, readable or not: of each tracker
/// whose links in effect aren't the settings file's.
pub(crate) fn picked(shared: &Shared, project: ProjectId) -> Vec<PickedLinks> {
    let Ok(root) = root_of(shared, project) else {
        return Vec::new();
    };
    let origin = origin(shared, project, &root);
    Picks::read(shared).picked(project, origin.as_deref())
}

/// [`picked`] as `sql` has it for `project`, whose checkout is at `root`, so that
/// a write can go by the pick in effect as it commits. It takes no lock.
///
/// # Errors
///
/// When the table can't be read.
pub(crate) fn picked_in(
    sql: &Connection,
    project: ProjectId,
    root: &Path,
) -> Result<Vec<PickedLinks>, StoreError> {
    let origin = crate::projects::origin_key_of(root);
    Ok(Picks::read_in(sql)?.picked(project, origin.as_deref()))
}

/// Files `links`, or with `None` that the settings file is followed, picked at
/// `picked_at` for `tracker` at `place`.
///
/// # Errors
///
/// When the table can't be written.
fn upsert(
    sql: &Transaction<'_>,
    place: &Place,
    tracker: LinkTracker,
    links: Option<&[IssueLink]>,
    picked_at: i64,
) -> Result<(), StoreError> {
    let (scope, id) = place.columns();
    let links = links
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| StoreError::Encode(error.to_string()))?;
    sql.execute(
        "INSERT INTO issue_links (scope, scope_id, tracker, links, picked_at) \
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (scope, scope_id, tracker) \
         DO UPDATE SET links = excluded.links, picked_at = excluded.picked_at",
        params![scope, id, tracker.as_str(), links, picked_at],
    )?;
    Ok(())
}

/// Removes the pick for `tracker` at `place`, and answers whether there was one.
///
/// # Errors
///
/// When the table can't be written.
fn remove(sql: &Transaction<'_>, place: &Place, tracker: LinkTracker) -> Result<bool, StoreError> {
    let (scope, id) = place.columns();
    let removed = sql.execute(
        "DELETE FROM issue_links WHERE scope = ?1 AND scope_id = ?2 AND tracker = ?3",
        params![scope, id, tracker.as_str()],
    )?;
    Ok(removed > 0)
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
        .try_for_each(|tracker| remove(sql, &Place::Project(project), tracker).map(drop))
}

/// The pick the shared item `key` names, read from `sql`, as it is sent; `None`
/// when there is none, or `key` names another kind of item.
///
/// # Errors
///
/// When the table or the pick can't be read.
pub(crate) fn shared_pick(
    sql: &Connection,
    key: &ItemKey,
) -> Result<Option<ItemValue>, StoreError> {
    let ItemKey::IssueLinks { origin, tracker } = key else {
        return Ok(None);
    };
    let found = sql
        .query_row(
            "SELECT links FROM issue_links \
             WHERE scope = 'origin' AND scope_id = ?1 AND tracker = ?2",
            params![origin, tracker.as_str()],
            |row| Ok(Pick::of(row, 0)),
        )
        .optional()?;
    let links = match found {
        None => return Ok(None),
        Some(Pick::FollowFile) => None,
        Some(Pick::Links(links)) => Some(links),
        Some(Pick::Unreadable) => {
            return Err(StoreError::Encode("unreadable Issue links".into()));
        }
    };
    Ok(Some(ItemValue::IssueLinks { links }))
}

/// Writes in `sql` what the shared item `key` holds, picked at `picked_at`:
/// `links`, or with `None` that the settings file is followed. Any other kind of
/// item writes nothing.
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
    match key {
        ItemKey::IssueLinks { origin, tracker } => upsert(
            sql,
            &Place::Origin(origin.clone()),
            *tracker,
            links,
            picked_at,
        ),
        _ => Ok(()),
    }
}

/// Forgets in `sql` the pick the shared item `key` names, as leaving the Fleet
/// does. Any other kind of item removes nothing.
///
/// # Errors
///
/// When the table can't be written.
pub(crate) fn remove_shared(sql: &Transaction<'_>, key: &ItemKey) -> Result<(), StoreError> {
    match key {
        ItemKey::IssueLinks { origin, tracker } => {
            remove(sql, &Place::Origin(origin.clone()), *tracker).map(drop)
        }
        _ => Ok(()),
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

/// Tells Settings of `shared` that the links in effect may have changed, the
/// Backlog, which Setup's Kaneo check follows, and whoever is shown the
/// automations.
pub(crate) fn changed(shared: &Shared) {
    crate::automation::pickup::takes::changed(shared);
    shared.automations.wake_engine();
    trackers::changed(shared);
    tell(shared);
}

/// Where the checkout of `project` in `shared` is.
///
/// # Errors
///
/// `unknown_project`.
pub(crate) fn root_of(shared: &Shared, project: ProjectId) -> Result<PathBuf, Failure> {
    shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())
        .ok_or(Failure::UnknownProject { project })
}

/// Makes the user's `change` to what `project` of `shared` takes issues of
/// `tracker` from, and tells the Fleet and the apps.
///
/// # Remarks
///
/// It is applied to what is in effect at this moment, whatever the app showed,
/// and filed where picks of the repository belong now. A pick of the Project's
/// own goes in the same transaction once there is one under its `origin`.
///
/// # Errors
///
/// `unknown_project`, `invalid_request` for a list `tracker` can't keep
/// ([`LinkTracker::accepts`]), `issue_links_unreadable` for anything but
/// following the file over a pick that can't be read,
/// `issue_links_file_unread` for a change of the settings file's list when the
/// file has a problem there, or `internal`.
pub(crate) async fn change(
    shared: &Arc<Shared>,
    project: ProjectId,
    tracker: LinkTracker,
    change: &LinkChange,
) -> Result<Response, Failure> {
    let root = root_of(shared, project)?;
    let turn = shared.fleet.items.lock().await;
    let origin = origin(shared, project, &root);
    let found = Picks::read(shared).find(project, origin.as_deref(), tracker);
    let Some(next) = made(change, &found, &settings::read(&root), tracker)? else {
        return Ok(Response::Done);
    };
    if next.links().is_some_and(|links| !tracker.accepts(links)) {
        return Err(Failure::InvalidRequest {
            field: "change".to_owned(),
        });
    }
    let place = origin.map_or(Place::Project(project), Place::Origin);
    let (me, picked_at) = (items::me(shared), trackers::now_ms());
    shared
        .state
        .store()
        .local(|sql| {
            if matches!(place, Place::Origin(_)) {
                remove(sql, &Place::Project(project), tracker)?;
            }
            keep(sql, &place, tracker, next.links(), me, picked_at)
        })
        .map_err(|error| {
            tracing::warn!(%error, "the picked Issue links couldn't be written");
            Failure::Internal
        })?;
    drop(turn);
    crate::fleet::share_soon(shared);
    changed(shared);
    Ok(Response::Done)
}

/// The pick for `tracker` that `change` makes of the one `found` in effect over
/// the settings file read as `file`; `None` when it changes nothing.
///
/// # Remarks
///
/// A list copied from a file that lost a part of it could name more than the
/// file does: Linear's teams without the projects they narrow. So nothing is
/// copied from one, while a pick that stands by itself can still be changed.
///
/// # Errors
///
/// `issue_links_unreadable` for anything but following the file over a pick that
/// can't be read, and `issue_links_file_unread` for a change of the file's list
/// when it couldn't be read whole.
fn made(
    change: &LinkChange,
    found: &Found,
    file: &Parsed,
    tracker: LinkTracker,
) -> Result<Option<Pick>, Failure> {
    if *change == LinkChange::Share && !found.this_clone {
        return Ok(None);
    }
    let follows = matches!(found.pick, None | Some(Pick::FollowFile));
    if follows
        && *change != LinkChange::FollowFile
        && let Some(path) = file.unread_links(tracker)
    {
        let path = path.to_owned();
        return Err(Failure::Integrations(
            IntegrationsFailure::IssueLinksFileUnread { path },
        ));
    }
    let file = named_by(&file.settings, tracker);
    let next = match found.clone().over(file) {
        Some(in_effect) => {
            let next = change.apply(&in_effect);
            let same = next.as_ref().map_or(follows, |next| *next == in_effect);
            if same && !found.this_clone {
                return Ok(None);
            }
            next
        }
        None if *change == LinkChange::FollowFile => None,
        None => return Err(UNREADABLE),
    };
    Ok(Some(next.map_or(Pick::FollowFile, Pick::Links)))
}

/// Files `links`, or that the file is followed, for `tracker` at `place` in
/// `sql`, and stamps the change as `me` at `picked_at` where it is shared.
///
/// # Errors
///
/// When the tables can't be read or written.
fn keep(
    sql: &Transaction<'_>,
    place: &Place,
    tracker: LinkTracker,
    links: Option<&[IssueLink]>,
    me: Option<MachineKey>,
    picked_at: i64,
) -> Result<(), StoreError> {
    let existing = remove(sql, place, tracker)?;
    upsert(sql, place, tracker, links, picked_at)?;
    let Some(key) = place.item(tracker) else {
        return Ok(());
    };
    Change {
        key,
        me,
        deleted: false,
        fresh: picked_at,
        existing,
    }
    .record(sql, None)
}

#[cfg(test)]
pub(crate) mod tests;
