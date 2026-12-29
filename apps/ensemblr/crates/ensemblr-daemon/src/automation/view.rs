//! What the app and the CLI are shown of a Project's automations: the
//! checkout's declarations, the store's on/off rows and runs, and the state
//! they come to (ADR 0250).

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_core::AutomationName;
use ensemblr_core::ProjectId;
use ensemblr_core::automation::declaration::{Automation, links_fingerprint};
use ensemblr_core::automation::state::{Approval, state_of};
use ensemblr_core::integrations::PickedLinks;
use ensemblr_protocol::{
    AutomationList, AutomationRunView, AutomationView, PickupLinks, PickupRepository,
};

use super::pickup;
use super::store;
use crate::fleet::runner;
use crate::integrations::links::{self, Links};
use crate::integrations::trackers::source::{self, Reading};
use crate::shared::Shared;
use crate::store::StoreError;

/// What a Project's list says while its checkout hasn't been made.
const NOT_FETCHED: &str = "the automation checkout hasn't been fetched yet";

/// The Issue links the pickups of a Project go by.
pub(super) struct ProjectLinks {
    /// Those the user picked in the app, which an approval covers.
    pub(super) picked: Vec<PickedLinks>,
    /// Those in effect of every tracker: the picked ones over the settings file
    /// as last verified.
    in_effect: Vec<PickedLinks>,
}

impl ProjectLinks {
    /// The links of `project` in `shared` now.
    pub(super) fn of(shared: &Shared, project: ProjectId) -> Self {
        let picked = links::picked(shared, project);
        let cached = shared.automations.cached(shared, project);
        let settings = cached.settings.unwrap_or_default();
        let in_effect = Links::over(&picked, &settings, &cached.unread_links).by_tracker();
        Self { picked, in_effect }
    }

    /// The fingerprint of those in effect, which turning a pickup on sends back.
    pub(super) fn shown(&self) -> [u8; 32] {
        links_fingerprint(&self.in_effect)
    }

    /// Those in effect as the user is shown them, named by what the accounts of
    /// `shared` have cached. A tracker that nothing names is left out.
    fn listed(&self, shared: &Shared) -> Vec<PickupLinks> {
        let picked = |tracker| self.picked.iter().any(|picked| picked.tracker == tracker);
        self.in_effect
            .iter()
            .map(|PickedLinks { tracker, links }| PickupLinks {
                tracker: *tracker,
                picked: picked(*tracker),
                rows: links
                    .as_deref()
                    .map(|links| links::view::rows(shared, *tracker, links)),
            })
            .filter(|links| {
                links.picked || links.rows.as_ref().is_some_and(|rows| !rows.is_empty())
            })
            .collect()
    }
}

/// One declared automation as the user sees it.
///
/// # Arguments
///
/// * `name` - its name.
/// * `declared` - what the checkout declares.
/// * `picked` - the Issue links picked in the app.
/// * `enabled` - what the user approved, if they turned it on.
/// * `last_fired_at` - when it last fired.
/// * `failing` - a run failed and none has succeeded since.
/// * `latest` - its newest run.
///
/// # Returns
///
/// The view, its state worked out from the fingerprint of what it shows
/// against the approved one, and its next due time only while it runs.
pub(crate) fn automation_view(
    name: AutomationName,
    declared: &Automation,
    picked: &[PickedLinks],
    enabled: Option<Approval>,
    last_fired_at: Option<i64>,
    failing: bool,
    latest: Option<AutomationRunView>,
) -> AutomationView {
    let state = state_of(declared.action.fingerprint(picked), enabled, failing);
    AutomationView {
        name,
        action: declared.action.clone(),
        every: declared.every,
        state,
        enabled_at: enabled.map(|approved| approved.enabled_at),
        last_fired_at,
        next_due_at: enabled.filter(|_| state.runs()).map(|approved| {
            approved
                .since(last_fired_at)
                .saturating_add(declared.every.as_millis())
        }),
        latest,
        pickup: None,
    }
}

/// Works out which repository the pickups of `project` read now, from the
/// verified settings, and keeps it for the lists pushed later, which run neither
/// git nor `gh`. A change is pushed, since an app drops an answer that a push of
/// the list overtook, one without this repository too. `None` while the checkout was never fetched or the Project is
/// gone.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
pub(super) async fn name_repository(
    shared: &Shared,
    project: ProjectId,
) -> Option<PickupRepository> {
    let settings = shared.automations.cached(shared, project).settings?;
    let root = links::root_of(shared, project).ok()?;
    let read = source::reading(shared, project, &root, &settings).await;
    let repository = match read {
        Ok(read) => PickupRepository::Read {
            name: read.as_ref().map(Reading::name),
        },
        Err(why) => PickupRepository::Unknown { why },
    };
    if shared
        .automations
        .put_repository(project, repository.clone())
    {
        push(shared, project);
    }
    Some(repository)
}

/// `project`'s automations as they stand: the declarations of its checkout's
/// last fetch with their state, whether a run holds the Project, the last
/// fetch's error and the Issue links in effect.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
///
/// # Errors
///
/// A [`StoreError`] when the store can't be read.
pub(crate) fn list(shared: &Shared, project: ProjectId) -> Result<AutomationList, StoreError> {
    let cached = shared.automations.cached(shared, project);
    let (enabled, fired, failing, latest, active) = {
        let store = shared.state.store();
        let mut latest = store::latest(&store, project)?;
        for run in latest.values_mut() {
            pickup::report::attach(&store, run)?;
        }
        (
            store::enabled(&store, project)?,
            store::last_fired(&store, project)?,
            store::failing(&store, project)?,
            latest,
            store::active(&store, project)?,
        )
    };
    let links = ProjectLinks::of(shared, project);
    let picked = &links.picked;
    let mut automations = cached
        .declared
        .as_deref()
        .map_or_else(Vec::new, |declared| {
            views(declared, picked, &enabled, &fired, &failing, &latest)
        });
    for view in &mut automations {
        let report = view.latest.as_ref().and_then(|run| run.pickup.as_ref());
        view.pickup = pickup::status(shared, project, view.name, &view.action, picked, report);
    }
    Ok(AutomationList {
        project,
        automations,
        busy: active.is_some(),
        repository_unreadable: runner::repository(shared, project).is_err(),
        active_pickups: u32::try_from(pickup::active(shared, project).len()).unwrap_or(u32::MAX),
        fetch_error: cached
            .fetch_error
            .or_else(|| cached.declared.is_none().then(|| NOT_FETCHED.to_owned())),
        links_shown: links.shown(),
        repository: shared.automations.repository(project),
        links: links.listed(shared),
    })
}

/// Tells every summaries subscriber how `project`'s automations stand now.
/// A Project that has been removed gets nothing. The hub keeps only the newest
/// list per Project for a subscriber that is behind, so the last change is
/// never lost.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project whose automations changed.
pub(crate) fn push(shared: &Shared, project: ProjectId) {
    if !shared.state.records().projects.contains_key(&project) {
        return;
    }
    match list(shared, project) {
        Ok(list) => shared.live.hub.automations_changed(&list),
        Err(error) => tracing::warn!(%project, %error, "couldn't read the automations to push"),
    }
}

/// [`push`] for every Project whose checkout declares something, after a
/// change that touched them all.
pub(crate) fn push_all(shared: &Shared) {
    let projects: Vec<ProjectId> = shared.state.records().projects.keys().copied().collect();
    projects
        .into_iter()
        .filter(|project| {
            shared
                .automations
                .cached(shared, *project)
                .declared
                .is_some()
        })
        .for_each(|project| push(shared, project));
}

/// The views of `declared`, in name order.
///
/// # Arguments
///
/// * `declared` - what the checkout declares.
/// * `picked` - the Issue links picked in the app.
/// * `enabled` - what the user approved, by automation.
/// * `fired` - when each last fired; one that is off shows none.
/// * `failing` - the automations whose runs are failing, off ones too.
/// * `latest` - each automation's newest run.
///
/// # Returns
///
/// One view per declared automation.
fn views(
    declared: &BTreeMap<AutomationName, Automation>,
    picked: &[PickedLinks],
    enabled: &BTreeMap<AutomationName, Approval>,
    fired: &BTreeMap<AutomationName, i64>,
    failing: &BTreeSet<AutomationName>,
    latest: &BTreeMap<AutomationName, AutomationRunView>,
) -> Vec<AutomationView> {
    let mut views: Vec<AutomationView> = declared
        .iter()
        .map(|(name, automation)| {
            automation_view(
                *name,
                automation,
                picked,
                enabled.get(name).copied(),
                enabled.get(name).and_then(|_| fired.get(name).copied()),
                failing.contains(name),
                latest.get(name).cloned(),
            )
        })
        .collect();
    views.sort_by(|first, second| first.name.as_str().cmp(second.name.as_str()));
    views
}

/// One automation of `project` as it stands, if its checkout declares it.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `name` - the automation.
///
/// # Errors
///
/// A [`StoreError`] when the store can't be read.
pub(crate) fn one(
    shared: &Shared,
    project: ProjectId,
    name: AutomationName,
) -> Result<Option<AutomationView>, StoreError> {
    Ok(list(shared, project)?
        .automations
        .into_iter()
        .find(|view| view.name == name))
}
