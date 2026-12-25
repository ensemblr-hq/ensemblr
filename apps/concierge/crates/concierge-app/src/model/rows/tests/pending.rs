//! Where the user's messages show before the history has them, and that
//! the daemon's copy takes a message's row without moving anything: the
//! row that says Claude is at work always comes after it.

use std::collections::HashSet;

use concierge_client::{Author, Update};
use concierge_core::OutputChange;

use super::{add, calls, changed, finish, finished_turn, fold, says, timeline, writes};
use crate::model::rows::{Fold, Row, rows};
use crate::model::timeline::Timeline;

/// What the Task view shows of `timeline`, `live` as in [`Fold`], with the
/// row that says Claude is at work where the view puts it.
fn on_screen(timeline: &Timeline, live: bool) -> Vec<Row> {
    let (open_turns, open_tools) = (HashSet::new(), HashSet::new());
    rows(
        timeline,
        &Fold {
            working: live || timeline.awaits_claude(),
            ..fold(live, &open_turns, &open_tools)
        },
    )
}

/// A turn that is over, its Outputs at its end.
fn done() -> Timeline {
    let mut kinds = finished_turn();
    kinds.push(writes("/s/march.csv", OutputChange::Created));
    let mut timeline = timeline(kinds);
    finish(&mut timeline);
    timeline
}

#[test]
fn the_answer_being_written_streams_in_under_a_message_on_its_way() {
    let mut timeline = timeline(vec![
        says(Author::User, "Sort my invoices"),
        calls("c1", "Bash"),
    ]);
    timeline.apply(Update::Text {
        delta: "Sorted".to_owned(),
    });
    let id = timeline.post("And March too", Vec::new(), 100_000);

    let pending = on_screen(&timeline, true);
    let at = pending.len() - 3;
    assert_eq!(
        pending.get(at..),
        Some(
            [
                Row::Pending { id, failed: false },
                Row::Partial,
                Row::Working
            ]
            .as_slice()
        )
    );

    // Its copy starts the turn the answer lands in, so the answer stays put.
    add(&mut timeline, 101, says(Author::User, "And March too"));
    let copied = on_screen(&timeline, true);
    assert_eq!(changed(&pending, &copied), Some((at..at + 1, 1)));
}

#[test]
fn a_message_sent_after_a_refused_one_shows_above_it_and_its_copy_takes_its_row() {
    let mut timeline = done();
    let refused = timeline.post("And April?", Vec::new(), 100_000);
    timeline.refuse(refused, "The Task is archived.".to_owned());
    let sent = timeline.post("And March?", Vec::new(), 110_000);

    let pending = on_screen(&timeline, false);
    let at = pending.len() - 3;
    assert_eq!(
        pending.get(at..),
        Some(
            [
                Row::Pending {
                    id: sent,
                    failed: false
                },
                Row::Pending {
                    id: refused,
                    failed: true
                },
                Row::Working
            ]
            .as_slice()
        )
    );

    add(&mut timeline, 111, says(Author::User, "And March?"));
    let copied = on_screen(&timeline, false);
    assert_eq!(changed(&pending, &copied), Some((at..at + 1, 1)));
}
