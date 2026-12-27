//! Which Machine of a Fleet runs automations (ADR 0276). Each Machine has the
//! last pick that named it and the last of those it stopped for. Two lists
//! merge as the higher of each, so the answer is the same however the lists
//! travelled, and every rule here is read from them. Pure: no I/O, no clock.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{FleetList, MachineKey};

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
    me: Option<MachineKey>,
    asked: bool,
    turned_away: &BTreeSet<MachineKey>,
) -> Result<(), Held> {
    if list.members.is_empty() && list.removed.is_empty() {
        return Ok(());
    }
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
    if asked { Ok(()) } else { Err(Held::Unasked) }
}

/// `list` with `machine` selected by `by`; the same list when it is selected
/// already.
#[must_use]
pub fn select(list: &FleetList, machine: MachineKey, by: MachineKey) -> FleetList {
    let held = list.automations.get(machine);
    if selected(list) == Some(machine) && held.and_then(Duty::owed).is_some() {
        return list.clone();
    }
    let highest = list
        .automations
        .iter()
        .map(|(_, duty)| duty.picked.revision)
        .max()
        .unwrap_or_default();
    let duty = Duty {
        picked: Pick {
            revision: highest.saturating_add(1),
            by,
        },
        stopped: held.and_then(|duty| duty.stopped),
    };
    with_duty(list, machine, duty)
}

/// `list` with `machine` stopped for `pick`: its own confirmation, or the
/// user's word that it won't come back. The same list when it has no duty.
#[must_use]
pub fn stopped(list: &FleetList, machine: MachineKey, pick: Pick) -> FleetList {
    let Some(duty) = list.automations.get(machine) else {
        return list.clone();
    };
    let duty = Duty {
        stopped: duty.stopped.max(Some(pick)),
        ..duty
    };
    with_duty(list, machine, duty)
}

/// `list` as `machine` joins it, with what it ran by itself still to stop. The
/// same list when it has a duty already.
#[must_use]
pub fn joined(list: &FleetList, machine: MachineKey) -> FleetList {
    if list.automations.get(machine).is_some() {
        return list.clone();
    }
    let duty = Duty {
        picked: Pick {
            revision: 0,
            by: machine,
        },
        stopped: None,
    };
    with_duty(list, machine, duty)
}

/// `list` with `machine`'s duty set to `duty`.
fn with_duty(list: &FleetList, machine: MachineKey, duty: Duty) -> FleetList {
    FleetList {
        automations: list.automations.with(machine, duty),
        ..list.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::{FleetMember, Removal};

    /// The key of 32 bytes `n`.
    fn key(n: u8) -> MachineKey {
        MachineKey([n; 32])
    }

    /// A list of the members 1 to 3 with nothing picked.
    fn fleet() -> FleetList {
        let member = |n: u8| FleetMember {
            key: key(n),
            environment: format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
                .parse()
                .unwrap_or_else(|_| panic!("an id")),
            name: n.to_string(),
            added_by: key(1),
            revision: 0,
            addresses: Vec::new(),
            hostnames: Vec::new(),
            port: 7362,
        };
        FleetList {
            members: (1..=3).map(|n| (key(n), member(n))).collect(),
            ..FleetList::default()
        }
    }

    #[test]
    fn a_list_reads_back_whole_and_one_without_duties_is_refused() {
        let list = select(&joined(&fleet(), key(1)), key(2), key(1));
        let mut wire = serde_json::to_value(&list).unwrap();
        assert_eq!(
            serde_json::from_value::<FleetList>(wire.clone()).unwrap(),
            list
        );

        wire.as_object_mut().unwrap().remove("automations");
        assert!(serde_json::from_value::<FleetList>(wire).is_err());
    }

    #[test]
    fn outside_a_fleet_an_environment_may_always_run() {
        assert_eq!(
            may_fire(&FleetList::default(), None, false, &BTreeSet::new()),
            Ok(())
        );
    }

    #[test]
    fn a_fleet_with_no_selection_runs_nothing() {
        assert_eq!(
            may_fire(&fleet(), Some(key(1)), true, &BTreeSet::new()),
            Err(Held::NoSelection)
        );
        assert_eq!(
            may_fire(&fleet(), None, true, &BTreeSet::new()),
            Err(Held::Leaving)
        );
        assert_eq!(
            may_fire(&fleet(), Some(key(9)), true, &BTreeSet::new()),
            Err(Held::Leaving)
        );
    }

    #[test]
    fn the_selected_machine_asks_first_and_the_others_name_it() {
        let list = select(&fleet(), key(2), key(1));

        assert_eq!(selected(&list), Some(key(2)));
        assert_eq!(
            may_fire(&list, Some(key(2)), false, &BTreeSet::new()),
            Err(Held::Unasked)
        );
        assert_eq!(
            may_fire(&list, Some(key(2)), true, &BTreeSet::new()),
            Ok(())
        );
        assert_eq!(
            may_fire(&list, Some(key(1)), true, &BTreeSet::new()),
            Err(Held::Elsewhere { machine: key(2) })
        );
        assert_eq!(select(&list, key(2), key(3)), list, "selected already");
    }

    #[test]
    fn a_move_waits_for_every_machine_that_has_not_stopped() {
        let first = select(&fleet(), key(1), key(1));
        let second = select(&first, key(2), key(1));
        let third = select(&second, key(3), key(2));

        assert_eq!(
            may_fire(&third, Some(key(3)), true, &BTreeSet::new()),
            Err(Held::WaitingFor {
                machines: vec![key(1), key(2)]
            })
        );
        let owed = stopping(&third);
        let done = owed.iter().fold(third.clone(), |list, (machine, pick)| {
            stopped(&list, *machine, *pick)
        });
        assert_eq!(
            may_fire(&done, Some(key(3)), true, &BTreeSet::new()),
            Ok(())
        );
    }

    #[test]
    fn a_member_that_turns_the_selected_machine_away_holds_it_until_it_is_removed() {
        let list = select(&select(&fleet(), key(1), key(1)), key(2), key(1));
        let turned = BTreeSet::from([key(3)]);

        assert_eq!(
            may_fire(&list, Some(key(2)), false, &turned),
            Err(Held::TurnedAway {
                machines: vec![key(3)]
            }),
            "it says so before it waits for another or says it hasn't asked"
        );
        assert_eq!(
            may_fire(&list, Some(key(1)), true, &turned),
            Err(Held::Elsewhere { machine: key(2) })
        );
        let mut without = select(&fleet(), key(2), key(1));
        without.members.remove(&key(3));
        without.removed.insert(
            key(3),
            Removal {
                key: key(3),
                removed_by: key(2),
            },
        );
        assert_eq!(may_fire(&without, Some(key(2)), true, &turned), Ok(()));
    }

    #[test]
    fn an_old_confirmation_never_covers_a_later_pick() {
        let first = select(&fleet(), key(1), key(1));
        let away = select(&first, key(2), key(2));
        let pick = stopping(&away)[0].1;
        let back = select(&select(&away, key(1), key(1)), key(2), key(2));

        let late = stopped(&back, key(1), pick);

        assert_eq!(stopping(&late).len(), 1);
        assert_eq!(stopping(&late)[0].0, key(1));
    }

    #[test]
    fn a_removed_selection_is_no_selection() {
        let mut list = select(&fleet(), key(1), key(1));
        list.members.remove(&key(1));
        list.removed.insert(
            key(1),
            Removal {
                key: key(1),
                removed_by: key(2),
            },
        );

        assert_eq!(selected(&list), None);
        assert_eq!(
            may_fire(&list, Some(key(2)), true, &BTreeSet::new()),
            Err(Held::NoSelection)
        );
        assert_eq!(
            may_fire(&list, Some(key(1)), true, &BTreeSet::new()),
            Err(Held::Leaving)
        );
    }

    #[test]
    fn a_machine_that_joins_has_its_own_runs_to_stop_and_selects_nobody() {
        let list = joined(&fleet(), key(3));

        assert_eq!(selected(&list), None);
        assert_eq!(stopping(&list).len(), 1);
        assert_eq!(joined(&list, key(3)), list);
        let picked = select(&list, key(1), key(1));
        assert_eq!(
            may_fire(&picked, Some(key(1)), true, &BTreeSet::new()),
            Err(Held::WaitingFor {
                machines: vec![key(3)]
            })
        );
    }

    #[test]
    fn a_merge_keeps_the_higher_pick_and_the_higher_stop() {
        let first = select(&fleet(), key(1), key(1));
        let moved = select(&first, key(2), key(1));
        let confirmed = stopped(&moved, key(1), stopping(&moved)[0].1);

        for merged in [
            first.automations.merge(&confirmed.automations),
            confirmed.automations.merge(&first.automations),
        ] {
            assert_eq!(merged, confirmed.automations);
        }
    }
}
