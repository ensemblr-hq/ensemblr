//! Which Machine of the Fleet runs automations, as one Environment sees it
//! (ADR 0276), and the limit it keeps for itself.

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
