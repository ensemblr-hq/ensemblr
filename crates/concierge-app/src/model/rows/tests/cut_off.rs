//! Turns a crash cut off: a `claude` that died mid-turn, or a daemon that
//! did. Their calls never get a real result, so none of them may look as if
//! it still ran.

use std::collections::HashSet;

use concierge_client::{Author, EntryKind, TurnOutcome, Update};

use super::{calls, fold, item, says, shown, timeline};
use crate::model::rows::{Row, rows};
use crate::model::timeline::TurnEnd;

/// What the daemon records for a call its dead `claude` left open.
fn cut_off(call: &str, reason: &str) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: reason.to_owned(),
        failed: true,
        refused: false,
    }
}

fn notice(text: &str) -> EntryKind {
    EntryKind::Notice {
        text: text.to_owned(),
        remedy: None,
    }
}

/// Why the work row of the first turn in `rows` says the turn failed.
fn failure(rows: &[Row]) -> Option<String> {
    rows.iter().find_map(|row| match row {
        Row::Work { summary, .. } => summary.failure.clone(),
        _ => None,
    })
}

#[test]
fn a_turn_whose_claude_died_says_why_once() {
    let reason = "Claude was stopped by a signal.";
    let mut timeline = timeline(vec![
        says(Author::User, "Count the files"),
        calls("c1", "Bash"),
        cut_off("c1", reason),
        notice(&format!("The turn failed: {reason}")),
    ]);
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: reason.to_owned(),
        },
    });

    // The daemon's notice stands for the turn's end; none is added.
    assert_eq!(timeline.items().len(), 3);
    assert_eq!(
        timeline.turn_end(0),
        Some(&TurnEnd::Failed {
            reason: reason.to_owned(),
            notice: Some(2),
        })
    );
    let shown = shown(&timeline, false);
    assert_eq!(failure(&shown).as_deref(), Some(reason));
    assert!(!shown.contains(&item(2)));
}

#[test]
fn a_turn_the_daemon_cut_off_reads_back_failed_with_its_notice() {
    let timeline = timeline(vec![
        says(Author::User, "Count the files"),
        calls("c1", "Bash"),
        cut_off(
            "c1",
            "The Concierge daemon stopped before this call finished.",
        ),
        notice("The turn was cut off: the Concierge daemon stopped while Claude worked on it."),
    ]);
    let open_turns = HashSet::from([0]);

    let rows = rows(&timeline, &fold(false, &open_turns, &HashSet::new()));

    assert_eq!(
        failure(&rows).as_deref(),
        Some("Bash failed: The Concierge daemon stopped before this call finished.")
    );
    assert!(rows.contains(&Row::Tool {
        item: 1,
        done: true,
        open: false,
        step: true,
        cut_off: false,
    }));
    assert!(rows.contains(&item(2)));
}

#[test]
fn a_call_a_finished_turn_left_without_a_result_reads_cut_off_not_running() {
    // As the history of a turn cut off before the daemon recorded it.
    let timeline = timeline(vec![
        says(Author::User, "Count the files"),
        calls("c1", "Bash"),
    ]);
    let open_turns = HashSet::from([0]);

    let rows = rows(&timeline, &fold(false, &open_turns, &HashSet::new()));

    assert!(rows.contains(&Row::Tool {
        item: 1,
        done: false,
        open: false,
        step: true,
        cut_off: true,
    }));
}
