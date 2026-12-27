//! Several Accounts on one Machine, as the tests write to them (ADR 0097).

use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, Automation, AutomationId,
    MachineId, RunMachines, TaskDefinition, Trigger,
};
use concierge_event::{Replicated, is_tombstone};
use concierge_store::{Ingested, Store};
use uuid::Uuid;

use super::{name, project_id, stream_after};

/// Where what belongs to no Account goes.
pub(crate) const HERE: AccountChoice = AccountChoice::ThisMachineOnly;

/// The `n`th Account's id.
pub(crate) fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(0xa00 + n))
}

/// The `n`th Account, as a place for things.
pub(crate) fn in_account(n: u128) -> AccountChoice {
    AccountChoice::Account(account(n))
}

/// The `n`th Automation, in the `project`th Project or in none, started at
/// login or wake on one Machine.
pub(crate) fn project_automation(n: u128, project: Option<u128>) -> Automation {
    let definition = TaskDefinition::new(
        "Summarise my inbox",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    let definition = match project {
        Some(project) => definition.in_project(project_id(project)),
        None => definition,
    };
    Automation::new(
        AutomationId::from_uuid(Uuid::from_u128(0x300 + n)),
        name("Inbox digest"),
        definition,
        Trigger::LoginOrWake,
        RunMachines::one(MachineId::from_uuid(Uuid::from_u128(0x500))),
    )
}

/// The stream `store` writes `account`'s events to.
pub(crate) fn stream(store: &Store, account: AccountChoice) -> MachineId {
    store.stream_for(account).unwrap()
}

/// Every event of `stream` that `store` holds, in sequence order.
pub(crate) fn events_of(store: &Store, stream: MachineId) -> Vec<Replicated> {
    stream_after(store, stream, 0, usize::MAX, usize::MAX).unwrap()
}

/// The payloads of `stream`'s events in `store` that are no tombstones.
pub(crate) fn live(store: &Store, stream: MachineId) -> Vec<String> {
    events_of(store, stream)
        .into_iter()
        .map(|event| event.payload)
        .filter(|payload| !is_tombstone(payload))
        .collect()
}

/// Hands `to` what `from` wrote in its stream of `account` and `to` doesn't
/// hold yet, as that Account's server would. Returns what `to` took in.
pub(crate) fn deliver_via(from: &Store, to: &mut Store, account: AccountId) -> Ingested {
    let stream = stream(from, AccountChoice::Account(account));
    let held = to
        .holds_for(account)
        .unwrap()
        .into_iter()
        .find_map(|(machine, top)| (machine == stream).then_some(top))
        .unwrap_or(0);
    let events = stream_after(from, stream, held, usize::MAX, usize::MAX).unwrap();
    to.ingest_via(account, events).unwrap()
}
