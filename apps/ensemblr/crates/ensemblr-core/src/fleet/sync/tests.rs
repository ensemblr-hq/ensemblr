use super::*;

/// A key that sorts by `first`.
fn key(first: u8) -> MachineKey {
    let mut bytes = [0_u8; 32];
    bytes[0] = first;
    MachineKey(bytes)
}

/// A present version at `revision`, written by the key `by` with `fresh`.
fn at(revision: u64, fresh: i64, by: u8) -> Stamp {
    Stamp {
        revision,
        deleted: false,
        renewal: 0,
        fresh,
        by: key(by),
    }
}

/// A tombstone at `revision`.
fn gone(revision: u64, by: u8) -> Stamp {
    Stamp {
        deleted: true,
        ..at(revision, 0, by)
    }
}

/// Stamps that differ in every field the order reads.
fn stamps() -> Vec<Stamp> {
    let mut all = Vec::new();
    for revision in 0..3 {
        for deleted in [false, true] {
            for renewal in 0..2 {
                for fresh in [0, 7] {
                    for by in [1, 2] {
                        all.push(Stamp {
                            revision,
                            deleted,
                            renewal,
                            fresh,
                            by: key(by),
                        });
                    }
                }
            }
        }
    }
    all
}

/// A row's name.
fn row(name: &str) -> ItemKey {
    ItemKey::AppRow {
        name: name.to_owned(),
    }
}

#[test]
fn a_higher_revision_wins_whatever_the_times_say() {
    assert!(at(2, 0, 9) > at(1, i64::MAX, 1));
}

#[test]
fn a_new_connection_beats_an_old_tombstone() {
    assert!(at(3, 0, 9) > gone(2, 1));
    assert_eq!(meet_account(Some(&gone(2, 1)), &at(3, 0, 9)), Meet::Take);
}

#[test]
fn a_refresh_never_beats_a_disconnect() {
    let refreshed = Stamp {
        renewal: 40,
        fresh: i64::MAX,
        ..at(1, 0, 1)
    };
    assert!(gone(2, 9) > refreshed);
}

#[test]
fn a_connection_beats_a_disconnect_of_the_same_revision() {
    assert!(at(2, 0, 9) > gone(2, 1));
}

#[test]
fn both_sides_pick_the_same_version() {
    let stamps = stamps();
    for a in &stamps {
        for b in &stamps {
            assert_eq!(a.max(b), b.max(a), "{a:?} and {b:?}");
            assert_eq!(a.cmp(b), b.cmp(a).reverse());
            assert_eq!(a == b, a.cmp(b) == Ordering::Equal);
            for c in &stamps {
                if a >= b && b >= c {
                    assert!(a >= c, "{a:?} {b:?} {c:?}");
                }
            }
        }
    }
}

/// What a side holds after meeting `theirs`.
fn after(ours: Stamp, theirs: Stamp) -> Stamp {
    match meet_account(Some(&ours), &theirs) {
        Meet::Take => theirs,
        Meet::KeepNext => Stamp {
            revision: theirs.revision + 1,
            ..ours
        },
        _ => ours,
    }
}

#[test]
fn an_exchange_leaves_two_accounts_on_one_version() {
    let stamps: Vec<Stamp> = stamps()
        .into_iter()
        .filter(|stamp| !(stamp.revision == 0 && stamp.deleted))
        .collect();
    for a in &stamps {
        for b in &stamps {
            let (first_a, first_b) = (after(*a, *b), after(*b, *a));
            let (second_a, second_b) = (after(first_a, first_b), after(first_b, first_a));
            assert_eq!(second_a, second_b, "{a:?} and {b:?}");
        }
    }
}

#[test]
fn two_unshared_rows_with_different_values_both_stay_on_their_machine() {
    let (mine, theirs) = (at(0, 0, 1), at(0, 0, 2));
    assert_eq!(meet_row(Some((&mine, false)), &theirs, key(1)), Meet::Mark);
    assert_eq!(meet_row(Some((&theirs, false)), &mine, key(2)), Meet::Mark);
}

#[test]
fn an_unshared_row_that_meets_the_fleets_is_marked_and_the_fleets_is_taken() {
    let (mine, fleets) = (at(0, 0, 1), at(1, 0, 2));
    assert_eq!(
        meet_row(Some((&mine, false)), &fleets, key(1)),
        Meet::MarkAndTake
    );
    assert_eq!(meet_row(Some((&fleets, false)), &mine, key(2)), Meet::Keep);
}

#[test]
fn an_unshared_row_with_the_same_value_becomes_the_fleets() {
    let (mine, fleets) = (at(0, 0, 1), at(1, 0, 2));
    assert_eq!(meet_row(Some((&mine, true)), &fleets, key(1)), Meet::Take);
    let (lower, higher) = (at(0, 0, 2), at(0, 0, 1));
    assert_eq!(meet_row(Some((&lower, true)), &higher, key(2)), Meet::Take);
    assert_eq!(meet_row(Some((&higher, true)), &lower, key(1)), Meet::Keep);
}

#[test]
fn an_unshared_row_outlives_an_old_tombstone() {
    assert_eq!(
        meet_row(Some((&at(0, 0, 1), false)), &gone(4, 2), key(1)),
        Meet::KeepNext
    );
}

#[test]
fn two_rows_shared_apart_at_revision_one_lose_no_typed_value() {
    let (winner, loser) = (at(1, 0, 1), at(1, 0, 2));
    assert_eq!(
        meet_row(Some((&loser, false)), &winner, key(2)),
        Meet::MarkAndTake
    );
    assert_eq!(meet_row(Some((&winner, false)), &loser, key(1)), Meet::Keep);
    assert_eq!(meet_row(Some((&loser, false)), &winner, key(3)), Meet::Take);
}

#[test]
fn the_more_recent_of_two_unshared_accounts_is_kept() {
    let (older, newer) = (at(0, 10, 1), at(0, 20, 2));
    assert_eq!(meet_account(Some(&older), &newer), Meet::Take);
    assert_eq!(meet_account(Some(&newer), &older), Meet::Keep);
}

#[test]
fn two_picks_at_one_revision_end_on_the_later_one_whoever_calls() {
    let (earlier, later) = (at(3, 10, 1), at(3, 20, 2));
    assert_eq!(after(earlier, later), later);
    assert_eq!(after(later, earlier), later);
}

#[test]
fn a_joining_machines_account_beats_a_tombstone_and_an_older_shared_one() {
    let joining = at(0, 20, 9);
    assert_eq!(meet_account(Some(&joining), &gone(3, 1)), Meet::KeepNext);
    assert_eq!(meet_account(Some(&joining), &at(1, 10, 1)), Meet::KeepNext);
    assert_eq!(meet_account(Some(&joining), &at(1, 30, 1)), Meet::Take);
}

#[test]
fn stamps_in_step_send_and_ask_for_nothing() {
    let held: BTreeMap<ItemKey, Stamp> = [(row("A"), at(1, 0, 1)), (row("B"), gone(2, 2))].into();
    assert_eq!(compare(&held, &held), Comparison::default());
}

#[test]
fn an_exchange_sends_the_newer_and_asks_for_what_is_missing() {
    let caller: BTreeMap<ItemKey, Stamp> = [
        (row("A"), at(2, 0, 1)),
        (row("B"), at(1, 0, 1)),
        (row("C"), at(0, 0, 1)),
    ]
    .into();
    let ours: BTreeMap<ItemKey, Stamp> = [
        (row("B"), at(3, 0, 2)),
        (row("C"), at(0, 0, 2)),
        (row("D"), at(1, 0, 2)),
    ]
    .into();
    let comparison = compare(&caller, &ours);
    assert_eq!(comparison.send, [row("B"), row("C"), row("D")]);
    assert_eq!(comparison.ask, [row("A"), row("C")]);
}

#[test]
fn a_key_reads_back_from_its_text() {
    let row = ItemKey::ProjectRow {
        origin: "github.com/a/b".to_owned(),
        name: "TOKEN".to_owned(),
    };
    let links = |tracker| ItemKey::IssueLinks {
        origin: "github.com/a/b".to_owned(),
        tracker,
    };
    for key in [row, links(LinkTracker::Linear), links(LinkTracker::Kaneo)] {
        assert_eq!(ItemKey::from_text(&key.to_text()), Some(key));
    }
    assert_ne!(
        links(LinkTracker::Linear).to_text(),
        links(LinkTracker::Kaneo).to_text()
    );
    assert_eq!(ItemKey::from_text("nonsense"), None);
}
