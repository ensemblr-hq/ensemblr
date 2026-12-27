//! Fleets of named Machines for the tests of the model and the state.

use ensemblr_client::{AutomationHost, AutomationList, MachineRef, Stopping};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::{Held, Pick};
use ensemblr_core::{EnvironmentId, ProjectId};

use super::{Checkout, Connection, Machine};
use crate::model::automations::testing::{list, view};

/// Environment `n`.
pub(crate) fn env(n: u8) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(u128::from(n)))
}

/// Machine `n`'s key.
pub(crate) fn key(n: u8) -> MachineKey {
    MachineKey([n; 32])
}

/// Project `n`.
pub(crate) fn project(n: u8) -> ProjectId {
    crate::model::workspaces::testing::project_id(u128::from(n))
}

/// Machine `n`, called `name`, as the Fleet's words name it.
pub(crate) fn named(n: u8, name: &str) -> MachineRef {
    MachineRef {
        key: key(n),
        environment: env(n),
        name: name.to_owned(),
    }
}

/// The pick Machine 1 made first.
pub(crate) fn pick() -> Pick {
    Pick {
        revision: 1,
        by: key(1),
    }
}

/// What Environment `n` says: in a Fleet, `selected` chosen and `stopping`
/// not yet stopped.
pub(crate) fn host(
    n: u8,
    selected: Option<MachineRef>,
    stopping: Vec<MachineRef>,
) -> AutomationHost {
    let held = match &selected {
        None => Some(Held::NoSelection),
        Some(chosen) if chosen.environment != env(n) => Some(Held::Elsewhere {
            machine: chosen.key,
        }),
        Some(_) if !stopping.is_empty() => Some(Held::WaitingFor {
            machines: stopping.iter().map(|machine| machine.key).collect(),
        }),
        Some(_) => None,
    };
    AutomationHost {
        environment: env(n),
        fleet: true,
        selected,
        stopping: stopping
            .into_iter()
            .map(|machine| Stopping {
                machine,
                pick: pick(),
            })
            .collect(),
        held,
        turned_away: Vec::new(),
        limit: None,
        needs_selection: false,
    }
}

/// Machine `n` of a Fleet, answering, with a clone of the repository and
/// Studio (2) selected.
pub(crate) fn machine(n: u8, name: &str) -> Machine {
    Machine {
        env: env(n),
        name: name.to_owned(),
        own: false,
        key: Some(key(n)),
        contact: Connection::Ready,
        host: Some(host(n, Some(named(2, "Studio")), Vec::new())),
        checkout: Some(Checkout {
            project: project(n),
            forge_host: Some("github.com".to_owned()),
        }),
        list: Some(listed(&[AutomationState::On])),
    }
}

/// A list with one automation in each of `states`.
pub(crate) fn listed(states: &[AutomationState]) -> AutomationList {
    let views = states
        .iter()
        .enumerate()
        .map(|(n, state)| view(&format!("job-{n}"), "just job", *state))
        .collect();
    list(views, false)
}

/// This Machine (1), Studio (2) selected, and a build box (3).
pub(crate) fn fleet() -> Vec<Machine> {
    vec![
        Machine {
            own: true,
            ..machine(1, "This Mac")
        },
        machine(2, "Studio"),
        machine(3, "build-box"),
    ]
}

/// `machines` with `words` as every member's host.
pub(crate) fn all_say(
    machines: Vec<Machine>,
    selected: Option<&MachineRef>,
    stopping: &[MachineRef],
) -> Vec<Machine> {
    machines
        .into_iter()
        .enumerate()
        .map(|(at, machine)| {
            let n = u8::try_from(at + 1).unwrap_or(u8::MAX);
            Machine {
                host: Some(host(n, selected.cloned(), stopping.to_vec())),
                ..machine
            }
        })
        .collect()
}
