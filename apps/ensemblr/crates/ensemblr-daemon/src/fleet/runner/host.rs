//! The socket's requests about the automations Machine (ADR 0276) and what the
//! apps are told of it. They ride the main socket and the Fleet's connection,
//! both closed to agents (ADR 0237), and the Control layer has no op for them.

use std::sync::Arc;

use ensemblr_core::fleet::automations::{Held, Pick, select, selected, stopped, stopping};
use ensemblr_core::fleet::{FleetList, MachineKey};
use ensemblr_protocol::{
    AutomationFailure, AutomationHost, AutomationRequest, Failure, MachineRef, Stopping,
};

use super::{allowed, changed, hear, moved_on, settle, still};
use crate::automation::{limit, store, view};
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
    let store = shared.state.store();
    Ok(AutomationHost {
        environment,
        fleet: !(list.members.is_empty() && list.removed.is_empty()),
        selected: selected(&list).and_then(|key| machine_of(&list, key)),
        stopping: stopping_of(&list),
        turned_away,
        needs_selection: held == Some(Held::NoSelection) && store::any_enabled(&store)?,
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
        Held::TurnedAway { .. } => turned_away_of(&list, Some(&held)),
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
        Held::NoSelection => "no Machine is chosen to run automations".to_owned(),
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
        AutomationRequest::SelectMachine { key } => select_machine(shared, key).await?,
        AutomationRequest::GiveUpMachine { key, pick } => give_up(shared, key, pick).await?,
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
/// was made in.
///
/// # Errors
///
/// `fleet.not_joined`, [`moved_on`] when this Machine changed Fleets meanwhile,
/// [`AutomationFailure::NotAMember`], or the store's.
async fn select_machine(shared: &Arc<Shared>, key: MachineKey) -> Result<(), Failure> {
    let asked = hear(shared).await?;
    let _turn = still(shared, asked)
        .await
        .ok_or_else(|| Failure::Automation(moved_on(shared)))?;
    let me = own_key(shared)?;
    let list = shared.fleet.list();
    if !list.members.contains_key(&key) {
        return Err(Failure::Automation(AutomationFailure::NotAMember));
    }
    requests::commit(shared, select(&list, key, me)).await
}

/// Takes the member `key` off the stopping list, on the user's word that it
/// won't come back. This Machine is plainly here, so what it runs has to end
/// first.
///
/// # Errors
///
/// `fleet.not_joined`, [`AutomationFailure::NotAMember`],
/// [`AutomationFailure::SelectionChanged`] when it doesn't owe `pick`,
/// [`AutomationFailure::Held`] when it is this Machine and a run is open, or
/// the store's.
async fn give_up(shared: &Arc<Shared>, key: MachineKey, pick: Pick) -> Result<(), Failure> {
    let _turn = shared.fleet.change.lock().await;
    let me = own_key(shared)?;
    let list = shared.fleet.list();
    if !list.members.contains_key(&key) {
        return Err(Failure::Automation(AutomationFailure::NotAMember));
    }
    if !stopping(&list).contains(&(key, pick)) {
        return Err(Failure::Automation(AutomationFailure::SelectionChanged));
    }
    if key == me && settle::is_running(shared) {
        return Err(Failure::Automation(refusal(
            shared,
            Held::WaitingFor { machines: vec![me] },
        )));
    }
    requests::commit(shared, stopped(&list, key, pick)).await
}
