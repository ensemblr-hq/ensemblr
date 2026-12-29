//! Pickup issue domains published before starts and before paying Fleet debts.
//!
//! - [`resolve`]: what a Project's pickups take, asked of the trackers under no lock.
//! - [`events`]: when that is asked, and what goes once nothing needs it.
//! - [`store`]: what is saved, which is written only under the Fleet's change lock.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ensemblr_core::fleet::FleetList;
use ensemblr_core::fleet::automations::TakesFrom;
use ensemblr_core::{ProjectId, SessionId, Tracker};
use ensemblr_protocol::PickupNotice;
use rusqlite::{Connection, Transaction};

use super::{PickedSession, at_work, hold, picked_sessions};
use crate::automation::{charge, store as approvals};
use crate::fleet::{requests, runner};
use crate::integrations::trackers::ready::Ready;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;

mod events;
mod resolve;
mod store;
pub(crate) use events::{before_stop, changed, schedule};
pub(crate) use resolve::{Basis, Candidate, refresh};
pub(super) use store::capture;
use store::{captures, resolved};

/// The latest successful resolution of one clone's enabled pickups.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Resolved {
    repository: Option<String>,
    sources: BTreeSet<TakesFrom>,
}

/// Whether `notices` name a tracker whose domains couldn't be read, so that what
/// was saved of the Project stays and is asked for again.
pub(super) fn unresolved(notices: &[PickupNotice]) -> bool {
    notices.iter().any(|notice| {
        matches!(
            notice,
            PickupNotice::Unread { .. }
                | PickupNotice::ForgeUnknown
                | PickupNotice::LinksUnreadable { .. }
                | PickupNotice::NotConnected { .. }
        )
    })
}

/// Publishes what `project` takes by `found`, under captured `repository`, if
/// `current` still holds under the change lock. An [`unresolved`] tracker keeps
/// what was saved of the Project beside it.
/// Returns the published domains; `None` when `current` doesn't hold.
/// # Errors
/// Refuses a changed key or a failed Fleet-list commit.
pub(super) async fn publish(
    shared: &Arc<Shared>,
    project: ProjectId,
    repository: Option<String>,
    found: &Ready,
    current: impl FnOnce() -> Result<bool, StoreError> + Send,
) -> Result<Option<BTreeSet<TakesFrom>>, StoreError> {
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    if !current()? {
        return Ok(None);
    }
    if runner::repository(shared, project).ok() != Some(repository.clone()) {
        return Err(StoreError::Refused(
            "the repository changed while resolving pickup sources",
        ));
    }
    let mut sources = found.sources.clone();
    let sources = store::edit(shared, &turn, |projects| {
        if unresolved(&found.notices)
            && let Some(saved) = projects.get(&project)
        {
            sources.extend(saved.sources.iter().cloned());
        }
        let resolved = Resolved {
            repository,
            sources: sources.clone(),
        };
        projects.insert(project, resolved);
        sources
    })?;
    commit(shared, &turn).await?;
    Ok(Some(sources))
}

/// Publishes the saved and outstanding domains of `shared` under `_turn`.
/// Returns whether all old work could be attributed.
/// # Errors
/// Returns failed reads or a failed Fleet-list commit.
async fn commit(shared: &Arc<Shared>, _turn: &runner::Turn) -> Result<bool, StoreError> {
    let mut next = shared.fleet.list();
    let covered = augment(shared, &mut next)?;
    if next != shared.fleet.list() {
        requests::commit(shared, next)
            .await
            .map_err(|_| StoreError::Refused("pickup sources could not be published"))?;
    }
    Ok(covered)
}

/// Checks whether committed publication of `repository` covers `sources`.
/// Outside a Fleet no publication is required; the caller checks the captured key.
pub(super) fn covers(
    shared: &Shared,
    repository: Option<&str>,
    sources: &BTreeSet<TakesFrom>,
) -> bool {
    let Some(secret) = shared.fleet.secret() else {
        return true;
    };
    shared
        .fleet
        .list()
        .takes
        .get(&secret.public())
        .and_then(|(_, repositories)| repositories.get(repository.unwrap_or_default()))
        .is_some_and(|published| sources.is_subset(published))
}

/// Adds known old pickup work to `next` without committing or calling itself.
/// Work without a source or repository identity is published as unknown, under
/// its Workspace's name.
/// Returns false when there is such work.
/// # Errors
/// Returns failures reading the saved domains or the outstanding charges.
pub(crate) fn augment(shared: &Shared, next: &mut FleetList) -> Result<bool, StoreError> {
    let Some(secret) = shared.fleet.secret() else {
        return Ok(true);
    };
    let me = secret.public();
    let (revision, published) = next.takes.get(&me).cloned().unwrap_or_default();
    let saved = resolved(shared)?;
    let charges = charge::all(shared)?;
    let captured = shared.state.store().read(captures)?;
    let drained = lock(&shared.automations.pickup_drained).clone();
    let mut covered = true;
    let mut takes: BTreeMap<String, BTreeSet<TakesFrom>> = BTreeMap::new();
    for resolved in saved.values().filter(|saved| !saved.sources.is_empty()) {
        let key = resolved.repository.clone().unwrap_or_default();
        takes
            .entry(key)
            .or_default()
            .extend(resolved.sources.iter().cloned());
    }
    for picked in picked_sessions(shared) {
        if drained.contains(&picked.session) && !at_work(shared, picked.session) {
            continue;
        }
        let known = held_sources(shared, &picked, &charges, &captured, &saved);
        covered &= known.is_some();
        let (keys, sources) = known.unwrap_or_else(|| unknown(shared, &picked));
        for key in keys {
            takes.entry(key).or_default().extend(sources.clone());
        }
    }
    if published != takes {
        let revision = revision
            .checked_add(1)
            .ok_or(StoreError::Refused("pickup source revision exhausted"))?;
        next.takes.insert(me, (revision, takes));
    }
    Ok(covered)
}

/// The reserved source of `picked`, whose work can't be attributed, under its
/// Workspace's name. The daemon logs each such Workspace once.
fn unknown(shared: &Shared, picked: &PickedSession) -> (BTreeSet<String>, BTreeSet<TakesFrom>) {
    let records = shared.state.records();
    let entry = records.workspaces.get(&picked.workspace);
    let name = entry.map_or_else(
        || picked.workspace.to_string(),
        |entry| entry.workspace.name.to_string(),
    );
    if lock(&shared.automations.takes_unattributed).insert(picked.workspace) {
        tracing::warn!(
            project = %picked.project,
            workspace = %picked.workspace,
            %name,
            "can't tell which issues a pickup's Workspace holds: other Machines wait for it"
        );
    }
    let source = TakesFrom::Forge {
        repository: String::new(),
    };
    (BTreeSet::from([name]), BTreeSet::from([source]))
}

/// Attributes `picked` in `shared` using saved `charges`, Session `captured`
/// domains and, while its clone can't be read, its Project's `saved` repository.
/// Returns repository keys and domains, or none when old work cannot be identified.
fn held_sources(
    shared: &Shared,
    picked: &PickedSession,
    charges: &[(ProjectId, String)],
    captured: &BTreeMap<SessionId, BTreeSet<TakesFrom>>,
    saved: &BTreeMap<ProjectId, Resolved>,
) -> Option<(BTreeSet<String>, BTreeSet<TakesFrom>)> {
    let sources = captured.get(&picked.session).cloned().or_else(|| {
        hold::issues_in(shared, picked.workspace)
            .iter()
            .map(|issue| issue_source(&issue.tracker, &issue.url))
            .collect()
    });
    let sources = sources.filter(|sources| !sources.is_empty())?;
    let current = runner::repository(shared, picked.project)
        .ok()
        .or_else(|| Some(saved.get(&picked.project)?.repository.clone()));
    let old = charges
        .iter()
        .filter(|(project, _)| *project == picked.project || *project == picked.by.project)
        .map(|(_, repository)| repository.clone());
    let repositories: BTreeSet<_> = current
        .map(Option::unwrap_or_default)
        .into_iter()
        .chain(old)
        .collect();
    (!repositories.is_empty()).then_some((repositories, sources))
}

/// Returns the domain of one `tracker` issue at `url`; unknown identities stay unknown.
pub(crate) fn issue_source(tracker: &Tracker, url: &str) -> Option<TakesFrom> {
    match tracker {
        Tracker::Linear(issue) => Some(TakesFrom::LinearTeam {
            organization: issue.organization.to_string(),
            id: issue.team.to_string(),
            name: issue
                .identifier
                .split('-')
                .next()
                .unwrap_or(&issue.identifier)
                .to_owned(),
        }),
        Tracker::Kaneo(issue) => Some(TakesFrom::KaneoProject {
            organization: issue.organization.to_string(),
            id: issue.project.to_string(),
            name: issue.project.to_string(),
        }),
        Tracker::Github { .. } | Tracker::Gitlab { .. } => {
            if url.contains(['?', '#']) {
                return None;
            }
            let (host, path) = ensemblr_core::project_key::host_and_path(url)?;
            let repository = path
                .split_once("/-/issues/")
                .or_else(|| path.split_once("/issues/"))?
                .0;
            Some(TakesFrom::Forge {
                repository: format!("{host}/{repository}").to_lowercase(),
            })
        }
        Tracker::Other => None,
    }
}

#[cfg(test)]
mod admission_tests;
#[cfg(test)]
pub(crate) mod tests;
