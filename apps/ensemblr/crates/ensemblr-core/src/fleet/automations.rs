//! Which Machine of a Fleet runs automations (ADR 0276). Each Machine has the
//! last pick that named it and the last of those it stopped for. Two lists
//! merge as the higher of each, so the answer is the same however the lists
//! travelled, and every rule here is read from them. Pure: no I/O, no clock.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{FleetList, MachineKey};

mod selection;
mod sources;
pub use selection::{follows, select};
pub use sources::TakesFrom;

/// One act of selecting a Machine. Ordered by `revision`, then `by`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Pick {
    /// One above the highest the selecting Machine had seen. 0 stands for what
    /// a Machine ran by itself before it joined, and selects nobody.
    pub revision: u64,
    /// The Machine whose daemon took the request.
    pub by: MachineKey,
}

/// What the Fleet knows of one Machine's turn at running automations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Duty {
    /// The last pick that named it.
    pub picked: Pick,
    /// The last of those it has stopped for.
    pub stopped: Option<Pick>,
}

impl Duty {
    /// The pick this Machine still has to stop for, if any.
    fn owed(self) -> Option<Pick> {
        (Some(self.picked) > self.stopped).then_some(self.picked)
    }
}

/// Each Machine's duty, by key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Duties(BTreeMap<MachineKey, Duty>);

impl Duties {
    /// The duty of `machine`, if it has one.
    #[must_use]
    pub fn get(&self, machine: MachineKey) -> Option<Duty> {
        self.0.get(&machine).copied()
    }

    /// Every Machine's duty, by key.
    pub fn iter(&self) -> impl Iterator<Item = (MachineKey, Duty)> {
        self.0.iter().map(|(machine, duty)| (*machine, *duty))
    }

    /// The higher `picked` and the higher `stopped` of each Machine.
    /// Commutative, associative and idempotent.
    #[must_use]
    pub fn merge(&self, other: &Self) -> Self {
        other
            .iter()
            .fold(self.clone(), |mut merged, (machine, theirs)| {
                merged
                    .0
                    .entry(machine)
                    .and_modify(|ours| {
                        *ours = Duty {
                            picked: ours.picked.max(theirs.picked),
                            stopped: ours.stopped.max(theirs.stopped),
                        };
                    })
                    .or_insert(theirs);
                merged
            })
    }

    /// These duties with `machine`'s set to `duty`.
    fn with(&self, machine: MachineKey, duty: Duty) -> Self {
        let mut next = self.clone();
        next.0.insert(machine, duty);
        next
    }

    /// The Machine of the highest pick that selects one: the higher pick, then
    /// the higher key, which breaks a tie a restored store can make.
    fn latest(&self) -> Option<MachineKey> {
        self.iter()
            .filter(|(_, duty)| duty.picked.revision >= 1)
            .max_by_key(|(machine, duty)| (duty.picked, *machine))
            .map(|(machine, _)| machine)
    }
}

impl FromIterator<(MachineKey, Duty)> for Duties {
    /// The duties `entries` list; of two for one Machine the last one wins.
    fn from_iter<T: IntoIterator<Item = (MachineKey, Duty)>>(entries: T) -> Self {
        Self(entries.into_iter().collect())
    }
}

/// Why an Environment starts no automation now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "held", rename_all = "snake_case")]
pub enum Held {
    /// It is leaving its Fleet, or can't tell which member it is.
    Leaving,
    /// Nobody is selected, or the selected Machine was removed.
    NoSelection,
    /// The clone and its last readable repository identity are unavailable.
    RepositoryUnreadable,
    /// Another Machine runs them.
    Elsewhere {
        /// The selected Machine.
        machine: MachineKey,
    },
    /// It is selected, and these members of its list don't admit it, as they
    /// don't a removed Machine (ADR 0279).
    TurnedAway {
        /// The members that turned it away.
        machines: Vec<MachineKey>,
    },
    /// It is selected, and these haven't stopped yet.
    WaitingFor {
        /// The Machines it waits for.
        machines: Vec<MachineKey>,
    },
    /// Another selected repository takes the same issues on another Machine.
    SharedIssues {
        /// The other repository, or the Workspace whose work can't be attributed.
        repository: String,
        /// Its selected Machine.
        machine: MachineKey,
        /// The source shared with that repository.
        from: Box<TakesFrom>,
    },
    /// It is selected, and hasn't yet asked its Fleet since start or wake.
    Unasked,
}

/// Whether `machine` is a member of `list` that wasn't removed.
fn is_member(list: &FleetList, machine: MachineKey) -> bool {
    list.members.contains_key(&machine) && !list.removed.contains_key(&machine)
}

/// The Machine that runs automations; `None` when nobody is selected or the
/// selected one is no member.
#[must_use]
pub fn selected(list: &FleetList) -> Option<MachineKey> {
    list.automations
        .latest()
        .filter(|machine| is_member(list, *machine))
}

/// The members that haven't stopped, each with the pick it has to stop for.
/// The Machine of the latest pick is never one of them.
#[must_use]
pub fn stopping(list: &FleetList) -> Vec<(MachineKey, Pick)> {
    let latest = list.automations.latest();
    list.automations
        .iter()
        .filter(|(machine, _)| Some(*machine) != latest && is_member(list, *machine))
        .filter_map(|(machine, duty)| duty.owed().map(|pick| (machine, pick)))
        .collect()
}

/// Whether `me` may start automations under `list`.
///
/// # Arguments
///
/// * `list` - the Fleet's list as this Environment knows it; empty outside any
///   Fleet, where it may.
/// * `repository` - the normalized origin, or `None` for the default.
/// * `me` - its own key, `None` when it has none or is leaving.
/// * `asked` - it has tried to reach its Fleet since it started or last woke.
/// * `turned_away` - the Machines whose last handshake with it ended in "not
///   admitted"; only those still members of `list` count.
///
/// # Errors
///
/// [`Held`] saying why not.
pub fn may_fire(
    list: &FleetList,
    repository: Option<&str>,
    me: Option<MachineKey>,
    asked: bool,
    turned_away: &BTreeSet<MachineKey>,
) -> Result<(), Held> {
    if list.members.is_empty() && list.removed.is_empty() {
        return Ok(());
    }
    let whole = list;
    let scoped = for_repository(list, repository);
    let list = &scoped;
    let me = me.filter(|me| is_member(list, *me)).ok_or(Held::Leaving)?;
    let machine = selected(list).ok_or(Held::NoSelection)?;
    if machine != me {
        return Err(Held::Elsewhere { machine });
    }
    if list.automations.get(me).and_then(Duty::owed).is_none() {
        return Err(Held::NoSelection);
    }
    let machines: Vec<MachineKey> = turned_away
        .iter()
        .copied()
        .filter(|machine| *machine != me && is_member(list, *machine))
        .collect();
    if !machines.is_empty() {
        return Err(Held::TurnedAway { machines });
    }
    let machines: Vec<MachineKey> = stopping(list)
        .into_iter()
        .map(|(machine, _)| machine)
        .collect();
    if !machines.is_empty() {
        return Err(Held::WaitingFor { machines });
    }
    if let Some(held) = sources::held(whole, repository, me) {
        return Err(held);
    }
    if asked { Ok(()) } else { Err(Held::Unasked) }
}

/// Returns `list` with `machine` stopped for the exact `pick` in `repository`.
/// A missing repository entry is its revision-zero debt. A default stop first
/// carries unpaid repository debts so unrelated work can continue draining.
#[must_use]
pub fn stopped(
    list: &FleetList,
    repository: Option<&str>,
    machine: MachineKey,
    pick: Pick,
) -> FleetList {
    if let Some(repository) = repository.filter(|key| list.repositories.contains_key(*key)) {
        return repository_stopped(list, repository, machine, pick);
    }
    let Some(duty) = list.automations.get(machine) else {
        return list.clone();
    };
    FleetList {
        automations: list.automations.with(
            machine,
            Duty {
                stopped: duty.stopped.max(Some(pick)),
                ..duty
            },
        ),
        repositories: list
            .repositories
            .iter()
            .map(|(key, duties)| {
                (
                    key.clone(),
                    if duties.get(machine).is_none() {
                        duties.with(machine, unentered(machine))
                    } else {
                        duties.clone()
                    },
                )
            })
            .collect(),
        ..list.clone()
    }
}

/// Returns `list` with `machine`'s exact `pick` paid in `repository` only.
fn repository_stopped(
    list: &FleetList,
    repository: &str,
    machine: MachineKey,
    pick: Pick,
) -> FleetList {
    let Some(duties) = list.repositories.get(repository) else {
        return list.clone();
    };
    let duty = duties.get(machine).unwrap_or_else(|| unentered(machine));
    let duties = duties.with(
        machine,
        Duty {
            stopped: duty.stopped.max(Some(pick)),
            ..duty
        },
    );
    let mut next = list.clone();
    next.repositories.insert(repository.to_owned(), duties);
    next
}

/// Returns a scoped view of `list` for `repository`, adding revision-zero
/// debts for default debtors without an entry. `None` uses the default.
#[must_use]
pub fn for_repository(list: &FleetList, repository: Option<&str>) -> FleetList {
    let Some(row) = repository.and_then(|key| list.repositories.get(key)) else {
        return list.clone();
    };
    let automations = list
        .automations
        .iter()
        .fold(row.clone(), |duties, (machine, duty)| {
            if duty.owed().is_some() && duties.get(machine).is_none() {
                duties.with(machine, unentered(machine))
            } else {
                duties
            }
        });
    FleetList {
        automations,
        ..list.clone()
    }
}

/// Returns the unpaid duty for `machine`'s work before it knew a scope.
fn unentered(machine: MachineKey) -> Duty {
    Duty {
        picked: Pick {
            revision: 0,
            by: machine,
        },
        stopped: None,
    }
}

/// `list` as `machine` joins it, with what it ran by itself still to stop. The
/// same list when it has a duty already.
#[must_use]
pub fn joined(list: &FleetList, machine: MachineKey) -> FleetList {
    if list.automations.get(machine).is_some() {
        return list.clone();
    }
    with_duty(list, machine, unentered(machine))
}

/// `list` with `machine`'s duty set to `duty`.
fn with_duty(list: &FleetList, machine: MachineKey, duty: Duty) -> FleetList {
    FleetList {
        automations: list.automations.with(machine, duty),
        ..list.clone()
    }
}

#[cfg(test)]
mod tests;
