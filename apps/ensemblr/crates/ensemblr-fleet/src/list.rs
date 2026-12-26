//! The Fleet list's merge (ADR 0192): the union of the members minus the
//! tombstones, in which a tombstone wins every merge. The automations duties
//! it carries take the higher of each value (ADR 0276).

use std::cmp::Ordering;

use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey, Removal};

/// The two lists merged. Commutative, associative and idempotent.
///
/// - A removed key is gone from the result, whichever list removed it.
/// - Of two entries for one key the higher `revision` wins, and at equal
///   revisions the one that sorts first, so both sides agree.
/// - An entry filed under another key than its own is dropped: it can't say
///   whose it is.
#[must_use]
pub fn merge(a: &FleetList, b: &FleetList) -> FleetList {
    let mut removed = a.removed.clone();
    for (key, removal) in &b.removed {
        removed
            .entry(*key)
            .and_modify(|held| {
                if removal.removed_by < held.removed_by {
                    *held = *removal;
                }
            })
            .or_insert(*removal);
    }

    let mut members = std::collections::BTreeMap::new();
    for (key, member) in a.members.iter().chain(&b.members) {
        if member.key != *key || removed.contains_key(key) {
            continue;
        }
        members
            .entry(*key)
            .and_modify(|held: &mut FleetMember| {
                if newer(member, held) {
                    *held = member.clone();
                }
            })
            .or_insert_with(|| member.clone());
    }
    FleetList {
        members,
        removed,
        automations: a.automations.merge(&b.automations),
    }
}

/// Whether `candidate` beats `held`: the higher revision, then a fixed order
/// of the rest of the entry.
fn newer(candidate: &FleetMember, held: &FleetMember) -> bool {
    let order = candidate.revision.cmp(&held.revision).then_with(|| {
        // Reversed: the entry that sorts first wins.
        sort_key(held).cmp(&sort_key(candidate))
    });
    order == Ordering::Greater
}

type SortKey<'a> = (
    &'a MachineKey,
    &'a str,
    &'a ensemblr_core::EnvironmentId,
    &'a [std::net::IpAddr],
    &'a [String],
    u16,
);

fn sort_key(member: &FleetMember) -> SortKey<'_> {
    (
        &member.added_by,
        &member.name,
        &member.environment,
        &member.addresses,
        &member.hostnames,
        member.port,
    )
}

/// Whether `key` may connect: a member, and not removed.
#[must_use]
pub fn admits(list: &FleetList, key: &MachineKey) -> bool {
    list.members.contains_key(key) && !list.removed.contains_key(key)
}

/// `list` with `key` removed by `by`. A key that is removed already keeps its
/// first tombstone.
#[must_use]
pub fn remove(list: &FleetList, key: MachineKey, by: MachineKey) -> FleetList {
    let mut next = list.clone();
    next.members.remove(&key);
    next.removed.entry(key).or_insert(Removal {
        key,
        removed_by: by,
    });
    next
}
