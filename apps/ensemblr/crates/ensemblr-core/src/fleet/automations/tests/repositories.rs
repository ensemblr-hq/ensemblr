//! Repository handover regressions through the public selection seam.

use super::*;

/// Returns `list` after paying all stopping debts of `repository`.
pub(super) fn clear(list: &FleetList, repository: Option<&str>) -> FleetList {
    stopping(&for_repository(list, repository))
        .iter()
        .fold(list.clone(), |list, (machine, pick)| {
            stopped(&list, repository, *machine, *pick)
        })
}

/// Returns `list` with `repositories` pinned to `machine` by Machine 1.
pub(super) fn pin(list: &FleetList, repositories: &[&str], machine: u8) -> FleetList {
    select(
        list,
        &repositories
            .iter()
            .map(|key| (*key).into())
            .collect::<Vec<_>>(),
        Some(key(machine)),
        key(1),
    )
    .unwrap()
}

/// Returns whether `machine` may fire for `repository` in `list` after asking.
pub(super) fn fire(list: &FleetList, repository: Option<&str>, machine: u8) -> Result<(), Held> {
    may_fire(list, repository, Some(key(machine)), true, &BTreeSet::new())
}

/// Verifies a default stop carries what a pinned repository is owed.
#[test]
fn a_default_stop_carries_what_a_pinned_repository_is_owed() {
    let first = pin(&fleet(), &[], 1);
    let row = pin(&first, &["r"], 2);
    let moved = pin(&row, &[], 3);
    let paid = clear(&moved, None);
    assert_eq!(fire(&paid, None, 3), Ok(()));
    assert_eq!(
        fire(&paid, Some("r"), 2),
        Err(Held::WaitingFor {
            machines: vec![key(1), key(3)]
        })
    );
    assert_eq!(paid.repositories["r"].get(key(1)).unwrap().stopped, None);
    assert_eq!(fire(&clear(&paid, Some("r")), Some("r"), 2), Ok(()));
}

/// Verifies a default move takes followers and leaves exceptions.
#[test]
fn a_default_move_takes_followers_and_leaves_exceptions() {
    let first = pin(&fleet(), &[], 1);
    let rows = pin(&pin(&first, &["r"], 2), &["s"], 3);
    let following = select(&rows, &["r".into()], None, key(1)).unwrap();
    assert!(follows(&following, "r"));
    assert!(!follows(&following, "s"));
    let moved = pin(&following, &[], 2);
    assert_eq!(selected(&for_repository(&moved, Some("r"))), Some(key(2)));
    assert_eq!(selected(&for_repository(&moved, Some("s"))), Some(key(3)));
    assert_eq!(
        moved.automations.get(key(2)).unwrap().picked,
        moved.repositories["r"].get(key(2)).unwrap().picked
    );
}

/// Verifies use the default follows it again.
#[test]
fn use_the_default_follows_it_again() {
    let first = pin(&fleet(), &[], 1);
    let pinned = pin(&first, &["r"], 2);
    let following = select(&pinned, &["r".into()], None, key(3)).unwrap();
    assert!(follows(&following, "r"));
    assert_eq!(
        selected(&for_repository(&following, Some("r"))),
        Some(key(1))
    );
    assert_eq!(
        select(&following, &["r".into()], None, key(3)).unwrap(),
        following
    );
}

/// Verifies a joiner owes every repository.
#[test]
fn a_joiner_owes_every_repository() {
    let list = clear(&pin(&pin(&fleet(), &[], 1), &["r"], 2), Some("r"));
    let joined = joined(&list, key(3));
    assert_eq!(
        fire(&joined, None, 1),
        Err(Held::WaitingFor {
            machines: vec![key(3)]
        })
    );
    assert_eq!(
        fire(&joined, Some("r"), 2),
        Err(Held::WaitingFor {
            machines: vec![key(3)]
        })
    );
    let row_paid = clear(&joined, Some("r"));
    assert_eq!(fire(&row_paid, Some("r"), 2), Ok(()));
    assert!(fire(&row_paid, None, 1).is_err());
}

/// Verifies a pin pays only its own synthetic zero.
#[test]
fn a_pin_pays_only_its_own_synthetic_zero() {
    let first = pin(&fleet(), &[], 1);
    let pinned = pin(&first, &["r"], 2);
    let paid = clear(&pinned, Some("r"));
    assert_eq!(fire(&paid, Some("r"), 2), Ok(()));
    assert_eq!(paid.automations, first.automations);
    assert_eq!(fire(&paid, None, 1), Ok(()));
}

/// Verifies every pick exceeds all repository and default revisions.
#[test]
fn every_pick_exceeds_all_repository_and_default_revisions() {
    let first = pin(&fleet(), &[], 1);
    let rows = pin(&pin(&first, &["r"], 2), &["s"], 3);
    let moved = pin(&rows, &[], 2);
    assert_eq!(moved.automations.get(key(2)).unwrap().picked.revision, 4);
    assert_eq!(
        pin(&moved, &["r"], 1).repositories["r"]
            .get(key(1))
            .unwrap()
            .picked
            .revision,
        5
    );
}

/// Verifies a pin on the default machine is still an exception.
#[test]
fn a_pin_on_the_default_machine_is_still_an_exception() {
    let first = pin(&fleet(), &[], 1);
    let pinned = pin(&first, &["r"], 1);
    assert!(!follows(&pinned, "r"));
    assert_eq!(pin(&pinned, &["r"], 1), pinned);
    assert_eq!(
        selected(&for_repository(&pin(&pinned, &[], 2), Some("r"))),
        Some(key(1))
    );
}

/// Verifies old json defaults rows and sources but keeps default duties required.
#[test]
fn old_json_defaults_rows_and_sources_but_keeps_default_duties_required() {
    let list = pin(&fleet(), &[], 1);
    let mut json = serde_json::to_value(&list).unwrap();
    json.as_object_mut().unwrap().remove("repositories");
    json.as_object_mut().unwrap().remove("takes");
    assert_eq!(serde_json::from_value::<FleetList>(json).unwrap(), list);
}

/// Verifies no remote uses the default and removed winners do not revive old picks.
#[test]
fn a_repository_without_a_remote_follows_the_default() {
    let first = pin(&fleet(), &[], 1);
    let pinned = pin(&first, &["r"], 2);
    assert_eq!(fire(&pinned, None, 1), Ok(()));
    let mut removed = pin(&pinned, &["r"], 3);
    removed.removed.insert(
        key(3),
        Removal {
            key: key(3),
            removed_by: key(1),
        },
    );
    assert_eq!(selected(&for_repository(&removed, Some("r"))), None);
    assert_eq!(fire(&removed, Some("r"), 2), Err(Held::NoSelection));
}

/// Verifies a stale repository stop never pays a later pick.
#[test]
fn a_stale_repository_stop_never_pays_a_later_pick() {
    let first = clear(&pin(&pin(&fleet(), &[], 1), &["r"], 2), Some("r"));
    let moved = pin(&first, &["r"], 3);
    let old = stopping(&for_repository(&moved, Some("r")))[0].1;
    let back = pin(&pin(&moved, &["r"], 2), &["r"], 3);
    let stale = stopped(&back, Some("r"), key(2), old);
    assert_eq!(stopping(&for_repository(&stale, Some("r"))).len(), 1);
    assert_eq!(
        fire(&stale, Some("r"), 3),
        Err(Held::WaitingFor {
            machines: vec![key(2)]
        })
    );
}

/// Independent repositories retain separate start permissions after one scope moves.
#[test]
fn two_repositories_run_on_two_machines() {
    let first = pin(&fleet(), &[], 1);
    let split = clear(&pin(&first, &["r"], 2), Some("r"));
    assert_eq!(fire(&split, Some("r"), 2), Ok(()));
    assert_eq!(fire(&split, Some("s"), 1), Ok(()));
    assert_eq!(
        fire(&split, Some("r"), 1),
        Err(Held::Elsewhere { machine: key(2) })
    );
    assert_eq!(
        fire(&split, Some("s"), 2),
        Err(Held::Elsewhere { machine: key(1) })
    );
}

/// A default selected before a row existed still owes that row its first entry.
#[test]
fn an_older_default_holds_a_pinned_repository() {
    let first = pin(&pin(&fleet(), &[], 1), &[], 3);
    let pinned = pin(&first, &["r"], 2);
    let first_paid = stopped(
        &pinned,
        Some("r"),
        key(1),
        Pick {
            revision: 0,
            by: key(1),
        },
    );
    assert_eq!(
        fire(&first_paid, Some("r"), 2),
        Err(Held::WaitingFor {
            machines: vec![key(3)]
        })
    );
    assert_eq!(fire(&clear(&first_paid, Some("r")), Some("r"), 2), Ok(()));
}

/// Verifies explicitly pinning a follower to the current default survives a default move.
#[test]
fn a_restored_follower_can_be_pinned_to_the_current_default() {
    let rows = pin(&pin(&fleet(), &[], 1), &["r"], 2);
    let following = select(&rows, &["r".into()], None, key(1)).unwrap();
    let pinned = pin(&following, &["r"], 1);
    assert!(!follows(&pinned, "r"));
    assert_eq!(
        selected(&for_repository(&pin(&pinned, &[], 2), Some("r"))),
        Some(key(1))
    );
}
