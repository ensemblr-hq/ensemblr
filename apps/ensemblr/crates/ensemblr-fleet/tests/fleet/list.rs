//! The list's merge, over generated lists.

use std::net::IpAddr;

use ensemblr_core::fleet::automations::{Duties, Duty, Pick};
use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey, Removal};
use ensemblr_fleet::{admits, merge, remove};

use crate::common::Rng;

fn key(n: u8) -> MachineKey {
    MachineKey([n; 32])
}

fn member(rng: &mut Rng, of: u8) -> FleetMember {
    let environment = format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{:02x}", rng.below(3));
    let address: IpAddr = [10, 0, 0, u8::try_from(rng.below(3)).unwrap_or(0)].into();
    FleetMember {
        key: key(of),
        environment: environment.parse().expect("an id"),
        name: ["a", "b", "c"][usize::try_from(rng.below(3)).unwrap_or(0)].to_owned(),
        added_by: key(u8::try_from(rng.below(4)).unwrap_or(0)),
        revision: rng.below(3),
        addresses: if rng.below(2) == 0 {
            vec![address]
        } else {
            Vec::new()
        },
        hostnames: if rng.below(2) == 0 {
            vec!["h".to_owned()]
        } else {
            Vec::new()
        },
        port: [7362, 7363][usize::try_from(rng.below(2)).unwrap_or(0)],
    }
}

/// A list drawn from `rng`: each of four Machines a member, removed or neither,
/// and duties for some of them.
fn list(rng: &mut Rng) -> FleetList {
    let mut list = FleetList::default();
    for of in 0..4 {
        match rng.below(3) {
            0 => {
                list.members.insert(key(of), member(rng, of));
            }
            1 => {
                let by = key(u8::try_from(rng.below(4)).unwrap_or(0));
                list.removed.insert(
                    key(of),
                    Removal {
                        key: key(of),
                        removed_by: by,
                    },
                );
            }
            _ => {}
        }
    }
    list.automations = duties(rng);
    list
}

/// Duties for some of the four Machines, their picks drawn close together so
/// that equal ones are common.
fn duties(rng: &mut Rng) -> Duties {
    let pick = |rng: &mut Rng| Pick {
        revision: rng.below(3),
        by: key(u8::try_from(rng.below(4)).unwrap_or(0)),
    };
    let mut entries = Vec::new();
    for of in 0..4 {
        if rng.below(2) == 0 {
            let picked = pick(rng);
            let stopped = (rng.below(2) == 0).then(|| pick(rng));
            entries.push((key(of), Duty { picked, stopped }));
        }
    }
    entries.into_iter().collect()
}

#[test]
fn merge_is_commutative_associative_and_idempotent_over_generated_lists() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..500 {
        let (a, b, c) = (list(&mut rng), list(&mut rng), list(&mut rng));
        assert_eq!(merge(&a, &b), merge(&b, &a), "commutative");
        assert_eq!(
            merge(&merge(&a, &b), &c),
            merge(&a, &merge(&b, &c)),
            "associative"
        );
        assert_eq!(merge(&a, &a), a, "idempotent");
        let once = merge(&a, &b);
        assert_eq!(
            merge(&once, &b),
            once,
            "the same list twice changes nothing"
        );
        assert_eq!(merge(&once, &a), once);
    }
}

#[test]
fn a_merged_list_never_holds_a_key_it_removed() {
    let mut rng = Rng(7);
    for _ in 0..500 {
        let merged = merge(&list(&mut rng), &list(&mut rng));
        for removed in merged.removed.keys() {
            assert!(!merged.members.contains_key(removed));
            assert!(!admits(&merged, removed));
        }
    }
}

#[test]
fn a_tombstone_beats_any_revision() {
    let mut rng = Rng(11);
    let mut theirs = member(&mut rng, 1);
    theirs.revision = u64::MAX;
    let mut a = FleetList::default();
    a.members.insert(key(1), theirs);
    let b = remove(&FleetList::default(), key(1), key(2));
    for merged in [merge(&a, &b), merge(&b, &a)] {
        assert!(merged.members.is_empty());
        assert!(merged.removed.contains_key(&key(1)));
        assert!(!admits(&merged, &key(1)));
    }
}

#[test]
fn a_removal_stays_through_a_later_entry_for_the_same_key() {
    let mut rng = Rng(13);
    let removed = remove(&FleetList::default(), key(1), key(2));
    let mut later = FleetList::default();
    later.members.insert(key(1), member(&mut rng, 1));
    let once = merge(&removed, &later);
    let again = merge(&once, &later);
    assert_eq!(once, again);
    assert!(!admits(&again, &key(1)));
}

#[test]
fn a_higher_revision_wins_an_entry() {
    let mut rng = Rng(17);
    let mut old = member(&mut rng, 1);
    old.revision = 3;
    old.name = "old".to_owned();
    let mut new = old.clone();
    new.revision = 4;
    new.name = "new".to_owned();
    let (mut a, mut b) = (FleetList::default(), FleetList::default());
    a.members.insert(key(1), old);
    b.members.insert(key(1), new);
    for merged in [merge(&a, &b), merge(&b, &a)] {
        assert_eq!(merged.members[&key(1)].name, "new");
    }
}

#[test]
fn equal_revisions_resolve_the_same_way_from_both_sides() {
    let mut rng = Rng(19);
    let mut one = member(&mut rng, 1);
    one.revision = 5;
    one.name = "one".to_owned();
    let mut other = one.clone();
    other.name = "other".to_owned();
    let (mut a, mut b) = (FleetList::default(), FleetList::default());
    a.members.insert(key(1), one);
    b.members.insert(key(1), other);
    assert_eq!(merge(&a, &b), merge(&b, &a));
}

#[test]
fn an_entry_filed_under_another_key_is_dropped_and_a_tombstone_is_kept() {
    let mut rng = Rng(23);
    let mut crooked = FleetList::default();
    crooked.members.insert(key(1), member(&mut rng, 2));
    assert!(merge(&crooked, &FleetList::default()).members.is_empty());

    let mut odd = FleetList::default();
    odd.removed.insert(
        key(1),
        Removal {
            key: key(9),
            removed_by: key(2),
        },
    );
    assert!(
        merge(&odd, &FleetList::default())
            .removed
            .contains_key(&key(1))
    );
}

#[test]
fn admits_is_true_only_for_a_member_that_is_not_removed() {
    let mut rng = Rng(29);
    let mut list = FleetList::default();
    list.members.insert(key(1), member(&mut rng, 1));
    list.members.insert(key(2), member(&mut rng, 2));
    assert!(admits(&list, &key(1)));
    assert!(!admits(&list, &key(3)), "a stranger");
    let list = remove(&list, key(1), key(2));
    assert!(!admits(&list, &key(1)), "a removed key");
    assert!(admits(&list, &key(2)));
}

#[test]
fn remove_keeps_the_first_tombstone_and_leaves_the_input_alone() {
    let mut rng = Rng(31);
    let mut list = FleetList::default();
    list.members.insert(key(1), member(&mut rng, 1));
    let first = remove(&list, key(1), key(2));
    let second = remove(&first, key(1), key(3));
    assert_eq!(second.removed[&key(1)].removed_by, key(2));
    assert!(list.members.contains_key(&key(1)), "the input is unchanged");
    // A key that was never a member is still tombstoned: it stays out.
    assert!(!admits(&remove(&list, key(7), key(2)), &key(7)));
}
