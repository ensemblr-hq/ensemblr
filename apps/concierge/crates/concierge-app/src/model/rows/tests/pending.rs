//! Where the user's messages show before the history has them, and that
//! the daemon's copy takes a message's row without moving anything: the
//! row that says Claude is at work always comes after it.

use concierge_client::{Author, TaskStatus, Update};
use concierge_core::OutputChange;

use super::{add, calls, finish, finished_turn, rows_of, says, timeline, writes};
use crate::model::rows::{Activity, Row, activity};
use crate::model::timeline::Timeline;

/// What the Task view shows of `timeline`, `live` as in [`Fold`], with the
/// row that says Claude is at work where the view puts it.
fn on_screen(timeline: &Timeline, live: bool) -> Vec<Row> {
    rows_of(timeline, live, live || timeline.awaits_claude(), &[])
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
fn a_sent_message_shows_after_the_last_turn_and_before_the_working_row() {
    let mut timeline = done();
    let before = on_screen(&timeline, false);
    assert!(
        matches!(before.last(), Some(Row::Outputs { .. })),
        "{before:?}"
    );

    let id = timeline.post("And March?", Vec::new(), 100_000);
    let after = on_screen(&timeline, false);

    assert_eq!(after.get(..before.len()), Some(before.as_slice()));
    assert_eq!(
        after.get(before.len()..),
        Some([Row::Pending { id, failed: false }, Row::Working].as_slice())
    );
    assert_eq!(activity(&timeline, false), Activity::Sending);
}

#[test]
fn its_copy_takes_its_row_and_nothing_moves() {
    let mut timeline = done();
    timeline.post("And March?", Vec::new(), 100_000);
    let mut history = super::History::default();
    super::follow(&mut history, &timeline, false);
    let pending = on_screen(&timeline, false);
    let at = pending.len() - 2;

    add(&mut timeline, 101, says(Author::User, "And March?"));
    let copied = on_screen(&timeline, false);
    assert_eq!(
        super::follow(&mut history, &timeline, false).edit,
        Some(crate::model::rows::Edit::Splice(at..at + 1, 1))
    );

    // The turn's six items, then the copy.
    assert!(
        matches!(copied.get(at), Some(Row::Item { item: 6, .. })),
        "{copied:?}"
    );
    // Before the daemon says the Task works, Claude is thinking about it.
    assert_eq!(copied.last(), Some(&Row::Working));
    assert_eq!(activity(&timeline, false), Activity::Thinking);

    timeline.apply(Update::Status {
        status: TaskStatus::Working,
    });
    assert_eq!(on_screen(&timeline, true), copied);
    assert_eq!(activity(&timeline, true), Activity::Thinking);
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

    let mut history = super::History::default();
    super::follow(&mut history, &timeline, true);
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
    assert_eq!(
        super::follow(&mut history, &timeline, true).edit,
        Some(crate::model::rows::Edit::Splice(at..at + 1, 1))
    );
    assert!(matches!(copied.get(at), Some(Row::Item { .. })));
}

#[test]
fn a_refused_message_keeps_its_place_and_nothing_says_claude_works() {
    let mut timeline = done();
    let id = timeline.post("And March?", Vec::new(), 100_000);
    let pending = on_screen(&timeline, false);

    timeline.refuse(id, "The Task is archived.".to_owned());
    let refused = on_screen(&timeline, false);

    assert_eq!(refused.len(), pending.len() - 1);
    assert_eq!(refused.last(), Some(&Row::Pending { id, failed: true }));
    assert!(!refused.contains(&Row::Working));
}

#[test]
fn a_message_sent_after_a_refused_one_shows_above_it_and_its_copy_takes_its_row() {
    let mut timeline = done();
    let refused = timeline.post("And April?", Vec::new(), 100_000);
    timeline.refuse(refused, "The Task is archived.".to_owned());
    let sent = timeline.post("And March?", Vec::new(), 110_000);

    let mut history = super::History::default();
    super::follow(&mut history, &timeline, false);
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
    assert_eq!(
        super::follow(&mut history, &timeline, false).edit,
        Some(crate::model::rows::Edit::Splice(at..at + 1, 1))
    );
    assert!(matches!(copied.get(at), Some(Row::Item { .. })));
}
