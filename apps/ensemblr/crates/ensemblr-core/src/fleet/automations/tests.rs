use super::*;
use crate::fleet::{FleetMember, Removal};

/// The key of 32 bytes `n`.
pub(super) fn key(n: u8) -> MachineKey {
    MachineKey([n; 32])
}

/// A list of the members 1 to 3 with nothing picked.
pub(super) fn fleet() -> FleetList {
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

/// Verifies a list reads back whole and one without duties is refused.
#[test]
fn a_list_reads_back_whole_and_one_without_duties_is_refused() {
    let list = select(&joined(&fleet(), key(1)), &[], Some(key(2)), key(1)).unwrap();
    let mut wire = serde_json::to_value(&list).unwrap();
    assert_eq!(
        serde_json::from_value::<FleetList>(wire.clone()).unwrap(),
        list
    );

    wire.as_object_mut().unwrap().remove("automations");
    assert!(serde_json::from_value::<FleetList>(wire).is_err());
}

/// Verifies outside a fleet an environment may always run.
#[test]
fn outside_a_fleet_an_environment_may_always_run() {
    assert_eq!(
        may_fire(&FleetList::default(), None, None, false, &BTreeSet::new()),
        Ok(())
    );
}

/// Verifies a fleet with no selection runs nothing.
#[test]
fn a_fleet_with_no_selection_runs_nothing() {
    assert_eq!(
        may_fire(&fleet(), None, Some(key(1)), true, &BTreeSet::new()),
        Err(Held::NoSelection)
    );
    assert_eq!(
        may_fire(&fleet(), None, None, true, &BTreeSet::new()),
        Err(Held::Leaving)
    );
    assert_eq!(
        may_fire(&fleet(), None, Some(key(9)), true, &BTreeSet::new()),
        Err(Held::Leaving)
    );
}

/// Verifies the selected machine asks first and the others name it.
#[test]
fn the_selected_machine_asks_first_and_the_others_name_it() {
    let list = select(&fleet(), &[], Some(key(2)), key(1)).unwrap();

    assert_eq!(selected(&list), Some(key(2)));
    assert_eq!(
        may_fire(&list, None, Some(key(2)), false, &BTreeSet::new()),
        Err(Held::Unasked)
    );
    assert_eq!(
        may_fire(&list, None, Some(key(2)), true, &BTreeSet::new()),
        Ok(())
    );
    assert_eq!(
        may_fire(&list, None, Some(key(1)), true, &BTreeSet::new()),
        Err(Held::Elsewhere { machine: key(2) })
    );
    assert_eq!(
        select(&list, &[], Some(key(2)), key(3)).unwrap(),
        list,
        "selected already"
    );
}

/// Verifies a move waits for every machine that has not stopped.
#[test]
fn a_move_waits_for_every_machine_that_has_not_stopped() {
    let first = select(&fleet(), &[], Some(key(1)), key(1)).unwrap();
    let second = select(&first, &[], Some(key(2)), key(1)).unwrap();
    let third = select(&second, &[], Some(key(3)), key(2)).unwrap();

    assert_eq!(
        may_fire(&third, None, Some(key(3)), true, &BTreeSet::new()),
        Err(Held::WaitingFor {
            machines: vec![key(1), key(2)]
        })
    );
    let owed = stopping(&third);
    let done = owed.iter().fold(third.clone(), |list, (machine, pick)| {
        stopped(&list, None, *machine, *pick)
    });
    assert_eq!(
        may_fire(&done, None, Some(key(3)), true, &BTreeSet::new()),
        Ok(())
    );
}

/// Verifies a member that turns the selected machine away holds it until it is removed.
#[test]
fn a_member_that_turns_the_selected_machine_away_holds_it_until_it_is_removed() {
    let list = select(
        &select(&fleet(), &[], Some(key(1)), key(1)).unwrap(),
        &[],
        Some(key(2)),
        key(1),
    )
    .unwrap();
    let turned = BTreeSet::from([key(3)]);

    assert_eq!(
        may_fire(&list, None, Some(key(2)), false, &turned),
        Err(Held::TurnedAway {
            machines: vec![key(3)]
        }),
        "it says so before it waits for another or says it hasn't asked"
    );
    assert_eq!(
        may_fire(&list, None, Some(key(1)), true, &turned),
        Err(Held::Elsewhere { machine: key(2) })
    );
    let mut without = select(&fleet(), &[], Some(key(2)), key(1)).unwrap();
    without.members.remove(&key(3));
    without.removed.insert(
        key(3),
        Removal {
            key: key(3),
            removed_by: key(2),
        },
    );
    assert_eq!(
        may_fire(&without, None, Some(key(2)), true, &turned),
        Ok(())
    );
}

/// Verifies an old confirmation never covers a later pick.
#[test]
fn an_old_confirmation_never_covers_a_later_pick() {
    let first = select(&fleet(), &[], Some(key(1)), key(1)).unwrap();
    let away = select(&first, &[], Some(key(2)), key(2)).unwrap();
    let pick = stopping(&away)[0].1;
    let back = select(
        &select(&away, &[], Some(key(1)), key(1)).unwrap(),
        &[],
        Some(key(2)),
        key(2),
    )
    .unwrap();

    let late = stopped(&back, None, key(1), pick);

    assert_eq!(stopping(&late).len(), 1);
    assert_eq!(stopping(&late)[0].0, key(1));
}

/// Verifies a removed selection is no selection.
#[test]
fn a_removed_selection_is_no_selection() {
    let mut list = select(&fleet(), &[], Some(key(1)), key(1)).unwrap();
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
        may_fire(&list, None, Some(key(2)), true, &BTreeSet::new()),
        Err(Held::NoSelection)
    );
    assert_eq!(
        may_fire(&list, None, Some(key(1)), true, &BTreeSet::new()),
        Err(Held::Leaving)
    );
}

/// Verifies a machine that joins has its own runs to stop and selects nobody.
#[test]
fn a_machine_that_joins_has_its_own_runs_to_stop_and_selects_nobody() {
    let list = joined(&fleet(), key(3));

    assert_eq!(selected(&list), None);
    assert_eq!(stopping(&list).len(), 1);
    assert_eq!(joined(&list, key(3)), list);
    let picked = select(&list, &[], Some(key(1)), key(1)).unwrap();
    assert_eq!(
        may_fire(&picked, None, Some(key(1)), true, &BTreeSet::new()),
        Err(Held::WaitingFor {
            machines: vec![key(3)]
        })
    );
}

/// Verifies a merge keeps the higher pick and the higher stop.
#[test]
fn a_merge_keeps_the_higher_pick_and_the_higher_stop() {
    let first = select(&fleet(), &[], Some(key(1)), key(1)).unwrap();
    let moved = select(&first, &[], Some(key(2)), key(1)).unwrap();
    let confirmed = stopped(&moved, None, key(1), stopping(&moved)[0].1);

    for merged in [
        first.automations.merge(&confirmed.automations),
        confirmed.automations.merge(&first.automations),
    ] {
        assert_eq!(merged, confirmed.automations);
    }
}

/// Verifies a pin waits for a busy default.
#[test]
fn a_pin_waits_for_a_busy_default() {
    let default = select(&fleet(), &[], Some(key(1)), key(1)).unwrap();
    let pinned = select(
        &default,
        &["git.test/acme/website".into()],
        Some(key(2)),
        key(1),
    )
    .unwrap();
    assert_eq!(
        stopping(&for_repository(&pinned, Some("git.test/acme/website"))),
        vec![(
            key(1),
            Pick {
                revision: 0,
                by: key(1)
            }
        )]
    );
}

/// Verifies a choice that splits shared issues is refused.
#[test]
fn a_choice_that_splits_shared_issues_is_refused() {
    let mut list = select(&fleet(), &[], Some(key(1)), key(1)).unwrap();
    let from = TakesFrom::LinearTeam {
        organization: "org".into(),
        id: "team".into(),
        name: "studio".into(),
    };
    list.takes.insert(
        key(1),
        (
            1,
            BTreeMap::from([
                (
                    "git.test/acme/website".into(),
                    BTreeSet::from([from.clone()]),
                ),
                (
                    "git.test/acme/service".into(),
                    BTreeSet::from([from.clone()]),
                ),
            ]),
        ),
    );
    assert_eq!(
        select(
            &list,
            &["git.test/acme/website".into()],
            Some(key(2)),
            key(1)
        ),
        Err(Held::SharedIssues {
            repository: "git.test/acme/service".into(),
            machine: key(1),
            from: Box::new(from),
        })
    );
}

mod repositories;
mod sources;
