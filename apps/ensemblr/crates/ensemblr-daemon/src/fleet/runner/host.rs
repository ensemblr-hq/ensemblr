//! The socket's requests about the automations Machine (ADR 0276) and what the
//! apps are told of it. They ride the main socket and the Fleet's connection,
//! both closed to agents (ADR 0237), and the Control layer has no op for them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ensemblr_core::fleet::automations::{
    Held, TakesFrom, follows, for_repository, select, selected, stopped, stopping,
};
use ensemblr_core::fleet::{FleetList, MachineKey};
use ensemblr_protocol::{
    AutomationFailure, AutomationHost, AutomationRequest, Failure, GiveUpScope, MachineGiveUp,
    MachineRef, RepositoryHost, ShownMachines, Stopping,
};

use super::{allowed, allowed_for, allowed_project, changed, hear, moved_on, settle, still};
use crate::automation::{charge, limit, pickup, store, view};
use crate::fleet::requests;
use crate::shared::Shared;
use crate::store::StoreError;

/// Logs a store error and answers the refusal the user sees. It takes the
/// error by value to serve as a `map_err` adapter.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a map_err adapter receives the error by value"
)]
fn store_failed(error: StoreError) -> Failure {
    tracing::warn!(%error, "the automation store failed");
    Failure::Automation(AutomationFailure::StoreFailed)
}

/// The member of `list` with `key`, as the automations pages name it.
fn machine_of(list: &FleetList, key: MachineKey) -> Option<MachineRef> {
    list.members.get(&key).map(|member| MachineRef {
        key,
        environment: member.environment,
        name: member.name.clone(),
    })
}

/// The members of `list` that haven't stopped.
fn stopping_of(list: &FleetList) -> Vec<Stopping> {
    stopping(list)
        .into_iter()
        .filter_map(|(key, pick)| machine_of(list, key).map(|machine| Stopping { machine, pick }))
        .collect()
}

/// The members of `list` that `held` says turned this Machine away.
fn turned_away_of(list: &FleetList, held: Option<&Held>) -> Vec<MachineRef> {
    match held {
        Some(Held::TurnedAway { machines }) => machines
            .iter()
            .filter_map(|key| machine_of(list, *key))
            .collect(),
        _ => Vec::new(),
    }
}

/// What this Environment knows of who runs automations.
///
/// # Errors
///
/// A [`StoreError`] when the limit or what is on can't be read.
fn host(shared: &Shared) -> Result<AutomationHost, StoreError> {
    let environment = crate::environment::facts(shared).environment;
    let list = shared.fleet.list();
    let held = allowed(shared).err();
    let turned_away = turned_away_of(&list, held.as_ref());
    let enabled = store::enabled_projects(&shared.state.store())?;
    let needs_selection = enabled
        .into_iter()
        .any(|project| allowed_project(shared, project) == Err(Held::NoSelection));
    let store = shared.state.store();
    Ok(AutomationHost {
        repositories: repositories(shared, &list),
        give_up: give_up_sets(&list),
        environment,
        fleet: !(list.members.is_empty() && list.removed.is_empty()),
        selected: selected(&list).and_then(|key| machine_of(&list, key)),
        stopping: stopping_for(&list, &list, held.as_ref()),
        turned_away,
        needs_selection,
        held,
        limit: limit::limit(&store)?,
    })
}

/// Tells every summaries subscriber what [`host`] says now.
pub(super) fn push(shared: &Shared) {
    match host(shared) {
        Ok(host) => shared.live.hub.automation_host(&host),
        Err(error) => tracing::warn!(%error, "couldn't read who runs automations to push it"),
    }
}

/// The refusal of a start that `held` stops, with the Machines it is about.
pub(crate) fn refusal(shared: &Shared, held: Held) -> AutomationFailure {
    let list = shared.fleet.list();
    let machines = match held {
        Held::SharedIssues { machine, .. } | Held::Elsewhere { machine } => {
            machine_of(&list, machine).into_iter().collect()
        }
        Held::WaitingFor { ref machines } => machines
            .iter()
            .filter_map(|key| machine_of(&list, *key))
            .collect(),
        Held::TurnedAway { .. } => turned_away_of(&list, Some(&held)),
        Held::RepositoryUnreadable => shared
            .fleet
            .secret()
            .and_then(|secret| machine_of(&list, secret.public()))
            .into_iter()
            .collect(),
        _ => stopping_of(&list)
            .into_iter()
            .map(|stopping| stopping.machine)
            .collect(),
    };
    AutomationFailure::Held {
        held,
        selected: selected(&list)
            .and_then(|key| machine_of(&list, key))
            .map(Box::new),
        machines,
    }
}

/// Why `held` cancelled a run that had no process yet, as the run's record says
/// it: English, with the Machines' names.
pub(crate) fn reason(shared: &Shared, held: &Held) -> String {
    let list = shared.fleet.list();
    let name = |key: &MachineKey| {
        machine_of(&list, *key).map_or_else(|| "another Machine".to_owned(), |known| known.name)
    };
    match held {
        Held::Elsewhere { machine } => {
            format!("automations run on {} now", name(machine))
        }
        Held::TurnedAway { machines } => {
            let names: Vec<String> = machines.iter().map(name).collect();
            format!(
                "this Machine is not let into the Fleet by {}",
                names.join(", ")
            )
        }
        Held::WaitingFor { machines } => {
            let names: Vec<String> = machines.iter().map(name).collect();
            format!("this Machine is waiting for {} to stop", names.join(", "))
        }
        Held::Unasked => {
            "this Machine is waiting to hear from its Fleet since it started or woke".to_owned()
        }
        Held::RepositoryUnreadable => {
            "this Machine can't read this repository's git remote. Check the clone here".to_owned()
        }
        Held::NoSelection => "no Machine is chosen to run automations".to_owned(),
        Held::SharedIssues {
            repository: workspace,
            machine,
            from,
        } if from.is_unknown() => format!(
            "a pickup's Workspace on {}, {workspace:?}, is still open, and which issues it holds can't be read there; archive that Workspace, or clone its repository again if it is missing",
            name(machine)
        ),
        Held::SharedIssues {
            repository,
            machine,
            from,
        } => format!(
            "shares issues with {repository} on {}: {from}",
            name(machine)
        ),
        Held::Leaving => "this Machine is leaving its Fleet".to_owned(),
    }
}

/// Answers `Host`, `SetLimit`, `SelectMachine` and `GiveUpMachine`.
///
/// # Errors
///
/// `fleet.not_joined` outside a Fleet, an [`AutomationFailure`] saying why a
/// change was refused, and `unsupported` for any other request.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    request: AutomationRequest,
) -> Result<AutomationHost, Failure> {
    match request {
        AutomationRequest::Host => {
            if allowed(shared) == Err(Held::Unasked) {
                super::ended(shared);
            }
        }
        AutomationRequest::SetLimit { limit } => {
            limit::set_limit(&mut shared.state.store(), limit).map_err(store_failed)?;
            changed(shared);
            view::push_all(shared);
        }
        AutomationRequest::SelectMachine {
            repositories,
            key,
            shown,
        } => select_machine(shared, &repositories, key, shown).await?,
        AutomationRequest::GiveUpMachine { key, scopes } => give_up(shared, key, &scopes).await?,
        _ => return Err(Failure::Unsupported),
    }
    host(shared).map_err(store_failed)
}

/// This Machine's key.
///
/// # Errors
///
/// `fleet.not_joined` when it is no member of a Fleet.
fn own_key(shared: &Shared) -> Result<MachineKey, Failure> {
    let secret = shared.fleet.secret().ok_or_else(requests::not_joined)?;
    Ok(secret.public())
}

/// Selects the member `key`. The Fleet is asked first, so the new pick is above
/// every one the members in reach know. The choice holds only for the Fleet it
/// was made in, and only while the Machines that were `shown` still run what it
/// is about.
///
/// # Errors
///
/// `fleet.not_joined`, [`moved_on`] when this Machine changed Fleets meanwhile,
/// [`AutomationFailure::SelectionChanged`] when others than `shown` run it,
/// [`AutomationFailure::NotAMember`], or the store's.
async fn select_machine(
    shared: &Arc<Shared>,
    repositories: &[String],
    key: Option<MachineKey>,
    shown: Option<ShownMachines>,
) -> Result<(), Failure> {
    if repositories.is_empty() && key.is_none() {
        return Err(Failure::InvalidRequest {
            field: "repositories".to_owned(),
        });
    }
    for repository in repositories {
        if !valid_repository(repository)
            || ensemblr_core::project_key::normalize(&format!("https://{repository}")).as_deref()
                != Some(repository.as_str())
        {
            return Err(Failure::InvalidRequest {
                field: "repositories".to_owned(),
            });
        }
    }
    let asked = hear(shared).await?;
    let _turn = still(shared, asked)
        .await
        .ok_or_else(|| Failure::Automation(moved_on(shared)))?;
    let me = own_key(shared)?;
    if let Some(shown) = shown
        && shown != ShownMachines::of(&host(shared).map_err(store_failed)?, repositories)
    {
        return Err(Failure::Automation(AutomationFailure::SelectionChanged));
    }
    let list = shared.fleet.list();
    if key.is_some_and(|key| !list.members.contains_key(&key) || list.removed.contains_key(&key))
        || (key.is_none() && selected(&list).is_none())
    {
        return Err(Failure::Automation(AutomationFailure::NotAMember));
    }
    let next = select(&list, repositories, key, me)
        .map_err(|held| Failure::Automation(refusal(shared, held)))?;
    requests::commit(shared, next).await
}

/// Takes the member `key` off the stopping list, on the user's word that it
/// won't come back. This Machine is plainly here, so what it runs has to end
/// first.
///
/// # Errors
///
/// `fleet.not_joined`, [`AutomationFailure::NotAMember`],
/// [`AutomationFailure::SelectionChanged`] when the displayed set changed,
/// [`AutomationFailure::Held`] when it is this Machine and a run is open, or
/// the store's.
async fn give_up(
    shared: &Arc<Shared>,
    key: MachineKey,
    scopes: &[GiveUpScope],
) -> Result<(), Failure> {
    let me = own_key(shared)?;
    let before = shared.fleet.list();
    let busy = key == me && own_work(shared, scopes).await;
    let _turn = shared.fleet.change.lock().await;
    let list = shared.fleet.list();
    if list != before || own_key(shared)? != me {
        return Err(Failure::Automation(AutomationFailure::SelectionChanged));
    }
    if !list.members.contains_key(&key) {
        return Err(Failure::Automation(AutomationFailure::NotAMember));
    }
    let expected = give_up_sets(&list)
        .into_iter()
        .find(|it| it.machine.key == key);
    let actual: BTreeSet<_> = scopes.iter().cloned().collect();
    if scopes.is_empty()
        || actual.len() != scopes.len()
        || expected.is_none_or(|it| it.scopes.into_iter().collect::<BTreeSet<_>>() != actual)
    {
        return Err(Failure::Automation(AutomationFailure::SelectionChanged));
    }
    let idle = || {
        key != me
            || !scopes
                .iter()
                .any(|scope| settle::is_running(shared, scope.repository.as_deref()))
    };
    let working = || Failure::Automation(refusal(shared, Held::WaitingFor { machines: vec![me] }));
    if busy || !idle() {
        return Err(working());
    }
    let mut list = list;
    if key == me && !pickup::takes::augment(shared, &mut list).map_err(store_failed)? {
        return Err(working());
    }
    let next = scopes.iter().fold(list, |list, scope| {
        stopped(&list, scope.repository.as_deref(), key, scope.stopping)
    });
    let paid = requests::commit_if(shared, next, idle).await?;
    paid.then_some(()).ok_or_else(working)
}

/// Every repository with its own row or published sources, in key order.
fn repository_keys(list: &FleetList) -> BTreeSet<String> {
    list.repositories
        .keys()
        .chain(list.takes.values().flat_map(|(_, rows)| {
            rows.iter()
                .filter(|(_, sources)| !sources.iter().any(TakesFrom::is_unknown))
                .map(|(repository, _)| repository)
        }))
        .filter(|key| !key.is_empty())
        .cloned()
        .collect()
}

/// The exact owed scopes of each Machine from `list`, including synthetic stops.
fn give_up_sets(list: &FleetList) -> Vec<MachineGiveUp> {
    let mut by_machine: BTreeMap<MachineKey, Vec<GiveUpScope>> = BTreeMap::new();
    for repository in std::iter::once(None).chain(list.repositories.keys().cloned().map(Some)) {
        let scope = for_repository(list, repository.as_deref());
        let newest = scope.automations.iter().map(|(_, duty)| duty.picked).max();
        if let Some(newest) = newest {
            for (key, stopping) in stopping(&scope) {
                by_machine.entry(key).or_default().push(GiveUpScope {
                    repository: repository.clone(),
                    stopping,
                    newest,
                });
            }
        }
    }
    by_machine
        .into_iter()
        .filter_map(|(key, scopes)| {
            machine_of(list, key).map(|machine| MachineGiveUp { machine, scopes })
        })
        .collect()
}

/// Repository choices and holds as this Environment sees `list`.
fn repositories(shared: &Shared, list: &FleetList) -> Vec<RepositoryHost> {
    repository_keys(list)
        .into_iter()
        .map(|repository| {
            let scope = for_repository(list, Some(&repository));
            let held = allowed_for(shared, Some(&repository)).err();
            RepositoryHost {
                selected: selected(&scope).and_then(|key| machine_of(list, key)),
                follows: follows(list, &repository),
                stopping: stopping_for(list, &scope, held.as_ref()),
                held,
                repository,
            }
        })
        .collect()
}

/// Whether `repository` is a canonical host/path rather than a local path or URL.
fn valid_repository(repository: &str) -> bool {
    repository.split_once('/').is_some_and(|(host, path)| {
        !host.is_empty()
            && !host.starts_with('.')
            && !host.contains(['@', '?', '#'])
            && !repository.contains(['?', '#'])
            && path
                .split('/')
                .all(|part| !part.is_empty() && !matches!(part, "." | ".."))
    })
}

/// Whether `shared` still has commands or held pickup issues in any confirmed `scopes`.
async fn own_work(shared: &Arc<Shared>, scopes: &[GiveUpScope]) -> bool {
    for scope in scopes {
        let repository = scope.repository.as_deref();
        let Ok(projects) = charge::charged(shared, repository) else {
            return true;
        };
        if settle::is_running(shared, repository)
            || pickup::holds_an_issue(shared, Some(&projects)).await
        {
            return true;
        }
    }
    false
}

/// Returns actual scope stops plus Machines `held` waits for in another scope of `list`.
fn stopping_for(list: &FleetList, scope: &FleetList, held: Option<&Held>) -> Vec<Stopping> {
    let mut waited = stopping_of(scope);
    if let Some(Held::WaitingFor { machines }) = held {
        for debt in give_up_sets(list) {
            if machines.contains(&debt.machine.key)
                && !waited
                    .iter()
                    .any(|entry| entry.machine.key == debt.machine.key)
                && let Some(owed) = debt.scopes.first()
            {
                waited.push(Stopping {
                    machine: debt.machine,
                    pick: owed.stopping,
                });
            }
        }
    }
    waited
}
