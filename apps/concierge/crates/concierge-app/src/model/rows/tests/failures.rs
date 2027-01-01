//! When a finished turn's work row calls out a failure: only when the turn
//! ended in an error, or Claude's last tool call failed and it said nothing
//! after. A call Claude got past, or one that was refused, isn't one.

use concierge_client::{Author, EntryCause, EntryKind, TurnOutcome, Update};
use concierge_core::{FailureCause, TurnFailure};

use super::{answer, calls, finish, item, returns, says, shown, timeline};
use crate::model::rows::Row;
use crate::model::timeline::{Item, Timeline};

/// The result of the call `call`: `output`, failed or refused as said.
fn result(call: &str, output: &str, failed: bool, refused: bool) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: output.to_owned(),
        failed,
        refused,
        cause: None,
    }
}

/// Why the work row of the first turn in `timeline` says the turn failed.
fn failure(timeline: &Timeline) -> Option<String> {
    shown(timeline, false)
        .into_iter()
        .find_map(|row| match row {
            Row::Work { summary, .. } => summary.failure,
            _ => None,
        })
}

#[test]
fn a_turn_claude_got_past_a_failed_call_in_calls_out_no_failure() {
    let mut timeline = timeline(vec![
        says(Author::User, "Open example.com in a Guest window"),
        calls("c1", "mcp__chrome__open"),
        result("c1", "No window with that id", true, false),
        calls("c2", "mcp__chrome__open"),
        returns("c2", false),
        says(Author::Claude, "It's open."),
    ]);
    finish(&mut timeline);

    assert_eq!(failure(&timeline), None);
}

#[test]
fn a_turn_that_ended_in_an_error_says_why_in_its_own_row_alone() {
    let mut timeline = timeline(vec![
        says(Author::User, "Sort my invoices"),
        calls("c1", "Bash"),
        returns("c1", false),
    ]);
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: "Claude took as many steps as it may.".to_owned(),
        },
    });

    assert_eq!(failure(&timeline), None);
    assert_eq!(shown(&timeline, false).last(), Some(&item(2)));
}

#[test]
fn a_failed_last_call_of_a_turn_that_ended_in_an_error_leaves_it_to_the_errors_row() {
    let mut timeline = timeline(vec![
        says(Author::User, "Clean up"),
        calls("c1", "Bash"),
        result("c1", "Exit code 1", true, false),
    ]);
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: "claude exited".to_owned(),
        },
    });

    assert_eq!(failure(&timeline), None);
}

#[test]
fn a_turn_that_ended_in_an_error_without_tool_calls_keeps_its_row() {
    let mut timeline = timeline(vec![says(Author::User, "Hi")]);
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: "claude exited".to_owned(),
        },
    });

    assert_eq!(shown(&timeline, false), [item(0), item(1)]);
}

#[test]
fn a_turn_whose_last_call_failed_with_nothing_said_after_says_which_failed() {
    let mut timeline = timeline(vec![
        says(Author::User, "Clean up"),
        says(Author::Claude, "Cleaning."),
        calls("c1", "Bash"),
        result(
            "c1",
            "\nExit code 1\nrm: cannot remove 'a': busy",
            true,
            false,
        ),
    ]);
    finish(&mut timeline);

    assert_eq!(
        failure(&timeline).as_deref(),
        Some("Bash failed: Exit code 1")
    );
    // What Claude said before the call still shows as its answer.
    assert!(shown(&timeline, false).contains(&answer(1)));
}

#[test]
fn a_failed_last_call_claude_answered_after_is_no_failure() {
    let mut timeline = timeline(vec![
        says(Author::User, "Clean up"),
        calls("c1", "Bash"),
        result("c1", "Exit code 1", true, false),
        says(Author::Claude, "That file is busy, so I left it."),
    ]);
    finish(&mut timeline);

    assert_eq!(failure(&timeline), None);
}

#[test]
fn a_refused_call_is_no_failure_even_last() {
    let mut timeline = timeline(vec![
        says(Author::User, "Delete the drafts"),
        calls("c1", "Bash"),
        result(
            "c1",
            "Permission to use Bash with command rm a has been denied.",
            true,
            true,
        ),
    ]);
    finish(&mut timeline);

    assert_eq!(failure(&timeline), None);
}

#[test]
fn a_turn_the_user_stopped_after_a_failed_call_is_no_failure() {
    let mut timeline = timeline(vec![
        says(Author::User, "Clean up"),
        calls("c1", "Bash"),
        result("c1", "Exit code 1", true, false),
    ]);
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Interrupted,
    });

    assert_eq!(failure(&timeline), None);
}

#[test]
fn a_long_reason_is_cut_to_one_short_line() {
    let mut timeline = timeline(vec![
        says(Author::User, "Go"),
        calls("c1", "Bash"),
        result("c1", &format!("{}\nmore", "x".repeat(300)), true, false),
    ]);
    finish(&mut timeline);

    let failure = failure(&timeline).unwrap();
    assert!(failure.ends_with('…'), "{failure}");
    assert_eq!(failure.chars().count(), 121);
}

#[test]
fn only_the_turn_that_failed_has_the_row() {
    let mut timeline = timeline(vec![
        says(Author::User, "First"),
        calls("c1", "Bash"),
        returns("c1", false),
        says(Author::Claude, "Done."),
    ]);
    finish(&mut timeline);
    super::add(&mut timeline, 5, says(Author::User, "Second"));
    super::add(&mut timeline, 6, calls("c2", "Bash"));
    super::add(&mut timeline, 7, returns("c2", false));
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: "Claude reached its spending limit.".to_owned(),
        },
    });

    let failed: Vec<usize> = (0..timeline.items().len())
        .filter(|&at| matches!(timeline.items().get(at), Some(Item::Failure(_))))
        .collect();
    assert_eq!(failed, [5]);
    assert_eq!(shown(&timeline, false).last(), Some(&item(5)));
}

/// A turn whose answer says `text`, and the notice that it failed as `failure`,
/// saying the same.
fn said_twice(failure: TurnFailure, text: &str) -> Timeline {
    timeline(vec![
        says(Author::User, "Sort my invoices"),
        says(Author::Claude, text),
        EntryKind::Notice {
            text: format!("The turn failed: {text}"),
            remedy: None,
            cause: Some(EntryCause {
                cause: FailureCause::said(failure, text),
                here: true,
            }),
        },
    ])
}

#[test]
fn an_error_an_older_concierge_kept_as_an_answer_too_is_said_once() {
    let old = said_twice(TurnFailure::Other, "Login expired");
    let refused = said_twice(TurnFailure::Refusal, "I can't help with that.");

    assert_eq!(old.items().len(), 2);
    assert!(matches!(old.items().last(), Some(Item::Failure(_))));
    assert_eq!(refused.items().len(), 3);
}
