//! Which Machine of the Fleet runs automations, as one Environment sees it
//! (ADR 0276), and the limit it keeps for itself.

use std::collections::BTreeMap;

use ensemblr_core::EnvironmentId;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::{Held, Pick};
use serde::{Deserialize, Serialize};

/// One member of the Fleet, as the automations pages name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineRef {
    /// Its Machine's key.
    pub key: MachineKey,
    /// Its Environment.
    pub environment: EnvironmentId,
    /// Its Machine's name.
    pub name: String,
}

/// A Machine that hasn't stopped yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stopping {
    /// The Machine.
    pub machine: MachineRef,
    /// The pick it has to stop for.
    pub pick: Pick,
}

/// What an Environment knows of who runs automations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationHost {
    /// Choices for repositories with a row or published sources.
    pub repositories: Vec<RepositoryHost>,
    /// Exact confirmation sets for Machines that owe stops.
    pub give_up: Vec<MachineGiveUp>,
    /// The Environment that says so.
    pub environment: EnvironmentId,
    /// Whether it is in a Fleet.
    pub fleet: bool,
    /// The selected Machine.
    pub selected: Option<MachineRef>,
    /// The members that haven't stopped.
    pub stopping: Vec<Stopping>,
    /// Why this Environment starts nothing now; `None` when it may.
    pub held: Option<Held>,
    /// The members that turned it away, when that is why it starts nothing.
    pub turned_away: Vec<MachineRef>,
    /// This Environment's own limit on pickups; `None` when each block's
    /// `max_active` holds.
    pub limit: Option<PickupLimit>,
    /// It is in a Fleet, nothing is selected, and an automation is on here.
    pub needs_selection: bool,
}

/// One scope the user saw a Machine still owe.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GiveUpScope {
    /// The repository, or the default scope with `None`.
    pub repository: Option<String>,
    /// The actual pick owed, including synthetic revision zero.
    pub stopping: Pick,
    /// The newest pick of this scope when displayed.
    pub newest: Pick,
}

/// The complete confirmation shown for one Machine, from one list snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineGiveUp {
    /// The Machine whose work will no longer hold any scope.
    pub machine: MachineRef,
    /// Every scope it owes; confirmation must return this exact set.
    pub scopes: Vec<GiveUpScope>,
}

/// Who runs one repository's automations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryHost {
    /// The canonical origin key.
    pub repository: String,
    /// Its selected Machine.
    pub selected: Option<MachineRef>,
    /// Whether its choice follows the default.
    pub follows: bool,
    /// Every Machine holding this repository, including shared issue waits.
    pub stopping: Vec<Stopping>,
    /// Why this Environment starts nothing for this repository.
    pub held: Option<Held>,
}

/// Which Machines a chooser showed as running what a selection is about.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownMachines {
    /// The default.
    pub default: Option<MachineKey>,
    /// The Machine of each repository that has a choice of its own, `None` for
    /// one no longer in the Fleet.
    pub own: BTreeMap<String, Option<MachineKey>>,
}

impl ShownMachines {
    /// What `host` says of the default and of `repositories`, or of every
    /// repository when there are none, as for a selection of the default.
    #[must_use]
    pub fn of(host: &AutomationHost, repositories: &[String]) -> Self {
        let key = |machine: &Option<MachineRef>| machine.as_ref().map(|machine| machine.key);
        let own = host.repositories.iter().filter(|one| {
            !one.follows && (repositories.is_empty() || repositories.contains(&one.repository))
        });
        Self {
            default: key(&host.selected),
            own: own
                .map(|one| (one.repository.clone(), key(&one.selected)))
                .collect(),
        }
    }
}
