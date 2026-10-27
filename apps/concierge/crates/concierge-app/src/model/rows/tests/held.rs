//! Messages that wait for another Machine's turn (ADR 0077): the history
//! says whose turn it is and shows each waiting message after it, in place
//! of the one on its way that the daemon already holds.

use std::collections::HashSet;
use std::path::PathBuf;

use concierge_client::{Author, EntryKind, HeldMessage, TaskStatus, Update};

use super::{add, fold, says, timeline};
use crate::model::rows::{Activity, Fold, Row, activity, rows};
use crate::model::timeline::Timeline;

/// What the Task view shows of `timeline`, the Task not at work here.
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

fn elsewhere(machine: &str) -> Update {
    Update::Status {
        status: TaskStatus::Elsewhere {
            machine: machine.to_owned(),
            by: None,
        },
    }
}

fn held_message(text: &str) -> HeldMessage {
    HeldMessage {
        text: text.to_owned(),
        attachments: Vec::new(),
    }
}

fn held(texts: &[&str]) -> Update {
    Update::HeldChanged {
        held: texts.iter().map(|text| held_message(text)).collect(),
    }
}

#[test]
fn a_turn_on_another_machine_shows_whose_it_is_after_the_history() {
    let mut timeline = timeline(vec![]);
    add(&mut timeline, 1, says(Author::User, "Start"));
    add(&mut timeline, 2, says(Author::Claude, "Done"));
    timeline.apply(elsewhere("desktop"));

    let shown = on_screen(&timeline, false);

    assert_eq!(timeline.elsewhere(), Some("desktop"));
    assert_eq!(
        shown.last(),
        Some(&Row::Elsewhere {
            machine: "desktop".to_owned(),
            by: None,
        })
    );
    // This Machine is not at work, so no working row.
    assert!(!shown.contains(&Row::Working));

    timeline.apply(Update::Status {
        status: TaskStatus::Idle,
    });
    assert_eq!(timeline.elsewhere(), None);
    assert!(
        !on_screen(&timeline, false)
            .iter()
            .any(|row| matches!(row, Row::Elsewhere { .. }))
    );
}

#[test]
fn a_turn_on_another_machine_shows_only_its_own_row_not_the_working_one() {
    let mut timeline = timeline(vec![]);
    add(&mut timeline, 1, says(Author::User, "Start"));
    add(&mut timeline, 2, says(Author::Claude, "Done"));
    timeline.apply(elsewhere("desktop"));
    // The message the other Machine works on syncs in after its turn began,
    // and one written here is on its way to be held.
    add(&mut timeline, 3, says(Author::User, "Really?"));
    timeline.post("Next one", Vec::new(), 100);

    let shown = on_screen(&timeline, false);

    assert!(!timeline.awaits_claude());
    assert!(!shown.contains(&Row::Working), "{shown:?}");
    assert_eq!(
        shown
            .iter()
            .filter(|row| matches!(row, Row::Elsewhere { .. }))
            .count(),
        1
    );

    // Its turn over, the message on its way waits for Claude here.
    timeline.apply(Update::Status {
        status: TaskStatus::Idle,
    });
    assert!(timeline.awaits_claude());
}

#[test]
fn held_messages_follow_the_daemons_list_and_show_oldest_first_after_the_turn() {
    let mut timeline = timeline(vec![]);
    timeline.apply(elsewhere("desktop"));
    timeline.apply(held(&["First", "Second"]));

    let shown = on_screen(&timeline, false);

    assert_eq!(
        shown.get(shown.len() - 3..),
        Some(
            [
                Row::Elsewhere {
                    machine: "desktop".to_owned(),
                    by: None,
                },
                Row::Held {
                    text: "First".to_owned(),
                    attachments: Vec::new(),
                },
                Row::Held {
                    text: "Second".to_owned(),
                    attachments: Vec::new(),
                },
            ]
            .as_slice()
        )
    );

    // The turn ended and the first one runs here: it leaves the list.
    timeline.apply(held(&["Second"]));
    let shown = on_screen(&timeline, false);
    assert!(!shown.contains(&Row::Held {
        text: "First".to_owned(),
        attachments: Vec::new(),
    }));
    assert!(shown.contains(&Row::Held {
        text: "Second".to_owned(),
        attachments: Vec::new(),
    }));

    timeline.apply(held(&[]));
    assert_eq!(timeline.held(), []);
}

#[test]
fn a_held_message_shows_its_attachments_beside_its_text() {
    let mut timeline = timeline(vec![]);
    timeline.apply(elsewhere("desktop"));
    let files = vec![PathBuf::from("/scratch/attachments/receipt.pdf")];
    timeline.apply(Update::HeldChanged {
        held: vec![HeldMessage {
            text: "File this".to_owned(),
            attachments: files.clone(),
        }],
    });

    let shown = on_screen(&timeline, false);

    assert!(shown.contains(&Row::Held {
        text: "File this".to_owned(),
        attachments: files,
    }));
}

#[test]
fn a_message_the_daemon_holds_is_never_on_its_way() {
    let mut timeline = timeline(vec![]);
    timeline.apply(elsewhere("desktop"));
    let id = timeline.post(" Next one ", Vec::new(), 100);
    // Until the daemon answers, it is on its way.
    assert!(timeline.is_posting());
    assert!(on_screen(&timeline, false).contains(&Row::Pending { id, failed: false }));

    // The daemon answered that it holds it: the bubble goes at once, and
    // the held list is what shows, as the daemon says it.
    timeline.withdraw(id);
    timeline.apply(held(&["Next one"]));
    let shown = on_screen(&timeline, false);

    assert!(!timeline.is_posting());
    assert!(!timeline.awaits_claude());
    assert!(!shown.contains(&Row::Pending { id, failed: false }));
    assert!(shown.contains(&Row::Held {
        text: "Next one".to_owned(),
        attachments: Vec::new(),
    }));
    assert!(!shown.contains(&Row::Working));
    assert_ne!(activity(&timeline, false), Activity::Sending);

    // Once it runs here the daemon's copy arrives.
    timeline.apply(held(&[]));
    add(&mut timeline, 200, says(Author::User, "Next one"));
    assert_eq!(timeline.pending(), []);
}

#[test]
fn a_held_message_that_is_dropped_leaves_nothing_on_its_way_and_no_working_row() {
    let mut timeline = timeline(vec![]);
    timeline.apply(elsewhere("desktop"));
    let id = timeline.post("Next one", Vec::new(), 100);
    timeline.withdraw(id);
    timeline.apply(held(&["Next one"]));

    // Stop, or the daemon stopping, drops it: the list empties, and the
    // history says so in a notice. No message of the user's is in the
    // history for it.
    timeline.apply(held(&[]));
    timeline.apply(Update::Status {
        status: TaskStatus::Idle,
    });
    add(
        &mut timeline,
        300,
        EntryKind::Notice {
            text: "A message was dropped.".to_owned(),
            remedy: None,
        },
    );
    let shown = on_screen(&timeline, false);

    assert_eq!(timeline.pending(), []);
    assert!(!timeline.is_posting());
    assert!(!timeline.awaits_claude());
    assert!(!shown.contains(&Row::Working));
    assert!(
        !shown
            .iter()
            .any(|row| matches!(row, Row::Pending { .. } | Row::Held { .. }))
    );
    assert_ne!(activity(&timeline, false), Activity::Sending);
}

#[test]
fn a_turn_elsewhere_says_whose_message_it_works_on() {
    let mut timeline = timeline(vec![]);
    timeline.apply(Update::Status {
        status: TaskStatus::Elsewhere {
            machine: "desktop".to_owned(),
            by: Some("ana@example.com".to_owned()),
        },
    });

    assert_eq!(timeline.elsewhere_by(), Some("ana@example.com"));
    assert_eq!(
        on_screen(&timeline, false).last(),
        Some(&Row::Elsewhere {
            machine: "desktop".to_owned(),
            by: Some("ana@example.com".to_owned()),
        })
    );

    timeline.apply(elsewhere("desktop"));
    assert_eq!(timeline.elsewhere_by(), None);
}
