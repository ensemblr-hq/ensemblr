//! The timeline's revision, which tells the Task view when its rows may
//! have changed: every change moves it on but Claude's answer growing.

use concierge_client::{Author, TurnOutcome, Update};

use super::{message, state};
use crate::model::timeline::Timeline;

fn text(delta: &str) -> Update {
    Update::Text {
        delta: delta.to_owned(),
    }
}

#[test]
fn only_claudes_answer_growing_leaves_the_revision_where_it_was() {
    let mut timeline = Timeline::new(vec![message(1, Author::User, "hi")], &state(None, vec![]));
    let read = timeline.revision();
    let reads = timeline.reads();

    // The answer's row appears with its first words.
    timeline.apply(text("Hel"));
    let started = timeline.revision();
    assert!(started > read);

    timeline.apply(text("lo"));
    timeline.apply(text(", Ada"));
    assert_eq!(timeline.revision(), started);
    assert_eq!(timeline.partial(), Some("Hello, Ada"));
    assert_eq!(timeline.reads(), reads);

    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Completed,
    });
    assert!(timeline.revision() > started);
}

#[test]
fn reading_the_history_again_and_sending_a_message_move_the_revision_on() {
    let mut timeline = Timeline::new(vec![message(1, Author::User, "hi")], &state(None, vec![]));
    let read = timeline.revision();
    let reads = timeline.reads();

    timeline.reread(vec![message(1, Author::User, "hi")], &state(None, vec![]));
    let reread = timeline.revision();
    assert!(reread > read);
    assert_eq!(timeline.reads(), reads + 1);

    let id = timeline.post("Thanks", Vec::new(), 2);
    let posted = timeline.revision();
    assert!(posted > reread);

    timeline.refuse(id, "The daemon is gone".to_owned());
    let refused = timeline.revision();
    assert!(refused > posted);

    assert!(timeline.withdraw(id).is_some());
    assert!(timeline.revision() > refused);
    assert_eq!(timeline.reads(), reads + 1);
}
