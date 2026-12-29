//! The list's merge, over generated lists.

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

use ensemblr_core::fleet::automations::{Duties, Duty, Pick, TakesFrom};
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
    list.repositories = ["r", "s"]
        .into_iter()
        .map(|key| (key.into(), duties(rng)))
        .collect();
    list.takes = (0..4)
        .filter(|of| !list.removed.contains_key(&key(*of)))
        .map(|of| {
            let source = TakesFrom::Forge {
                repository: format!("git.test/acme/app{}", rng.below(3)),
            };
            (
                key(of),
                (
                    rng.below(3),
                    BTreeMap::from([("r".into(), BTreeSet::from([source]))]),
                ),
            )
        })
        .collect();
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

/// Verifies concurrent row picks and a stop converge in every merge order.
#[test]
fn rows_merge_in_any_order() {
    use ensemblr_core::fleet::automations::{for_repository, select, stopped, stopping};
    let mut rng = Rng(31);
    let mut fleet = FleetList::default();
    for of in 1..=3 {
        fleet.members.insert(key(of), member(&mut rng, of));
    }
    let first = select(&fleet, &[], Some(key(1)), key(1))
        .expect("a member selection without pickup sources must be valid");
    let a = select(&first, &["r".into()], Some(key(2)), key(2))
        .expect("a member selection without pickup sources must be valid");
    let b = select(&first, &["r".into(), "s".into()], Some(key(3)), key(3))
        .expect("a member selection without pickup sources must be valid");
    let (machine, pick) = stopping(&for_repository(&a, Some("r")))[0];
    let c = stopped(&a, Some("r"), machine, pick);
    let expected = merge(&merge(&a, &b), &c);
    for (a, b, c) in [
        (&a, &b, &c),
        (&a, &c, &b),
        (&b, &a, &c),
        (&b, &c, &a),
        (&c, &a, &b),
        (&c, &b, &a),
    ] {
        assert_eq!(merge(&merge(a, b), c), expected);
        assert_eq!(merge(a, &merge(b, c)), expected);
    }
    assert_eq!(
        ensemblr_core::fleet::automations::selected(&for_repository(&expected, Some("r"))),
        Some(key(3))
    );
}

/// Verifies source revisions and content break ties until removal drops them.
#[test]
fn sources_use_revision_then_content_and_removal_wins() {
    let publication = |revision, repository: &str| {
        (
            revision,
            BTreeMap::from([(
                "r".into(),
                BTreeSet::from([TakesFrom::Forge {
                    repository: repository.into(),
                }]),
            )]),
        )
    };
    let a = FleetList {
        takes: BTreeMap::from([(key(1), publication(1, "git.test/acme/a"))]),
        ..FleetList::default()
    };
    let b = FleetList {
        takes: BTreeMap::from([(key(1), publication(1, "git.test/acme/b"))]),
        ..FleetList::default()
    };
    let c = FleetList {
        takes: BTreeMap::from([(key(1), publication(2, "git.test/acme/a"))]),
        ..FleetList::default()
    };
    assert_eq!(merge(&a, &b), merge(&b, &a));
    assert_eq!(merge(&a, &b).takes, b.takes);
    assert_eq!(merge(&merge(&a, &b), &c).takes, c.takes);
    assert_eq!(merge(&a, &merge(&b, &c)), merge(&merge(&a, &b), &c));
    let removed = remove(&b, key(1), key(2));
    assert!(removed.takes.is_empty());
    assert!(merge(&removed, &c).takes.is_empty());
    assert!(merge(&c, &removed).takes.is_empty());
}

/// Verifies shared-source safety requires a completed exchange of whole lists.
#[test]
fn without_a_completed_exchange_shared_sources_are_unseen() {
    use ensemblr_core::fleet::automations::{for_repository, may_fire, select, stopped, stopping};
    let mut rng = Rng(47);
    let base = FleetList {
        members: (1..=2).map(|of| (key(of), member(&mut rng, of))).collect(),
        ..FleetList::default()
    };
    let base = select(&base, &[], Some(key(1)), key(1))
        .expect("a member selection without pickup sources must be valid");
    let base = select(&base, &["r".into()], Some(key(1)), key(1))
        .expect("a member selection without pickup sources must be valid");
    let base = select(&base, &["s".into()], Some(key(2)), key(1))
        .expect("a member selection without pickup sources must be valid");
    let base = stopping(&for_repository(&base, Some("s")))
        .into_iter()
        .fold(base, |list, (machine, pick)| {
            stopped(&list, Some("s"), machine, pick)
        });
    let source = TakesFrom::LinearTeam {
        organization: "acme".into(),
        id: "studio".into(),
        name: "studio".into(),
    };
    let published = |machine, repository: &str| FleetList {
        takes: BTreeMap::from([(
            key(machine),
            (
                1,
                BTreeMap::from([(repository.into(), BTreeSet::from([source.clone()]))]),
            ),
        )]),
        ..base.clone()
    };
    let a = published(1, "r");
    let b = published(2, "s");
    assert_eq!(
        may_fire(&a, Some("r"), Some(key(1)), true, &BTreeSet::new()),
        Ok(())
    );
    assert_eq!(
        may_fire(&b, Some("s"), Some(key(2)), true, &BTreeSet::new()),
        Ok(())
    );
    let exchanged = merge(&a, &b);
    assert!(may_fire(&exchanged, Some("r"), Some(key(1)), true, &BTreeSet::new()).is_err());
    assert!(may_fire(&exchanged, Some("s"), Some(key(2)), true, &BTreeSet::new()).is_err());
}

/// Leaving and removal discard publications without reviving an older row selection.
#[test]
fn leaving_and_removal_clear_or_ignore_rows() {
    use ensemblr_core::fleet::automations::{for_repository, may_fire, select, selected};
    let mut rng = Rng(51);
    let list = FleetList {
        members: (1..=2).map(|of| (key(of), member(&mut rng, of))).collect(),
        ..FleetList::default()
    };
    let first = select(&list, &["r".into()], Some(key(1)), key(1))
        .expect("a member selection without pickup sources must be valid");
    let mut latest = select(&first, &["r".into()], Some(key(2)), key(1))
        .expect("a member selection without pickup sources must be valid");
    latest.takes.insert(
        key(2),
        (
            1,
            BTreeMap::from([(
                "r".into(),
                BTreeSet::from([TakesFrom::Forge {
                    repository: "git.test/acme/website".into(),
                }]),
            )]),
        ),
    );
    for by in [key(1), key(2)] {
        let removed = remove(&latest, key(2), by);
        let merged = merge(&removed, &first);
        assert!(merged.takes.is_empty());
        assert!(merged.repositories.contains_key("r"));
        assert_eq!(selected(&for_repository(&merged, Some("r"))), None);
        assert!(may_fire(&merged, Some("r"), Some(key(1)), true, &BTreeSet::new()).is_err());
    }
}
