//! Turns a crash cut off: a `claude` that died mid-turn, or a daemon that
//! did. Their calls never get a real result, so none of them may look as if
//! it still ran.

use concierge_client::{Author, EntryCause, EntryKind, TurnOutcome, Update};
use concierge_core::{FailureCause, TurnFailure};

use super::{calls, item, rows_of, says, shown, timeline};
use crate::model::rows::{Row, Step};
use crate::model::timeline::Item;

/// What the daemon records for a call its dead `claude` left open.
fn cut_off(call: &str, reason: &str) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: reason.to_owned(),
        failed: true,
        refused: false,
        cause: None,
    }
}

fn notice(text: &str) -> EntryKind {
    EntryKind::Notice {
        text: text.to_owned(),
        remedy: None,
        cause: None,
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
fn a_turn_whose_claude_died_says_why_once_in_a_row_of_its_own() {
    let reason = "Claude stopped. Send a message to start it again. (stopped by a signal)";
    let mut timeline = timeline(vec![
        says(Author::User, "Count the files"),
        calls("c1", "Bash"),
        cut_off("c1", reason),
        EntryKind::Notice {
            text: format!("The turn failed: {reason}"),
            remedy: None,
            cause: Some(EntryCause {
                cause: FailureCause::bare(TurnFailure::Crash { exit: None }),
                here: true,
            }),
        },
    ]);
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: reason.to_owned(),
        },
    });

    // What the daemon recorded stands for the turn's end; nothing is added.
    assert_eq!(timeline.items().len(), 3);
    assert!(matches!(
        timeline.items().get(2),
        Some(Item::Failure(failed)) if failed.message == reason
    ));
    let shown = shown(&timeline, false);
    assert_eq!(failure(&shown), None);
    assert!(shown.contains(&item(2)));
}

#[test]
fn a_turn_the_daemon_cut_off_reads_back_failed_with_its_notice() {
    let timeline = timeline(vec![
        says(Author::User, "Count the files"),
        calls("c1", "Bash"),
        cut_off("c1", "Concierge stopped before this step finished."),
        notice("Send a message to continue. Concierge stopped while Claude was working."),
    ]);

    let rows = rows_of(&timeline, false, false, &[super::Fold::Turn(0)]);

    assert_eq!(
        failure(&rows).as_deref(),
        Some("Bash failed: Concierge stopped before this step finished.")
    );
    assert!(rows.contains(&Row::Tool {
        item: 1,
        done: true,
        open: false,
        step: Step::Work,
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

    let rows = rows_of(&timeline, false, false, &[super::Fold::Turn(0)]);

    assert!(rows.contains(&Row::Tool {
        item: 1,
        done: false,
        open: false,
        step: Step::Work,
        cut_off: true,
    }));
}
