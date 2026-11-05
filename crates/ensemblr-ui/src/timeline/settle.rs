//! How a turn settles: once it ends, the work between its prompt and its
//! answer folds into one line, "Worked for 9s · 4 tool calls", that opens
//! the ledger in place. What still needs the user never folds, a failed
//! call stays in view under the fold, and a turn that failed keeps its
//! ledger open.
//!
//! An app that hands the module whole turns calls [`settle`]; one that
//! folds its own history, as Concierge does from its daemon's turns, maps
//! straight to lines with a [`Entry::Work`] of its own.

use super::model::{CallState, Entry, Id, Line, Turn, TurnState, WorkLine};

/// The lines `turn` shows, its work folded once it ended; `open` when the
/// user opened its work line.
#[must_use]
pub fn settle(turn: &Turn, open: bool) -> Vec<Line> {
    if turn.state == TurnState::Running {
        return turn.lines.clone();
    }
    let lines = &turn.lines;
    let start =
        usize::from(matches!(lines.first(), Some(line) if matches!(line.entry, Entry::Prompt(_))));
    let answer = lines
        .iter()
        .rposition(|line| matches!(line.entry, Entry::Answer(_)))
        .filter(|&at| at >= start);
    let end = answer.unwrap_or(lines.len());
    let middle = lines.get(start..end).unwrap_or_default();
    if !middle.iter().any(|line| folds(&line.entry)) {
        return lines.clone();
    }
    let open = open || turn.state == TurnState::Failed;
    let (folded, kept): (Vec<&Line>, Vec<&Line>) =
        middle.iter().partition(|line| folds(&line.entry));
    let calls = folded
        .iter()
        .filter(|line| matches!(line.entry, Entry::Tool(_)))
        .count();
    let failed_calls = folded.iter().filter(|line| is_failed_call(line)).count();
    let head = lines.get(..start).unwrap_or_default();
    let work_id = head
        .first()
        .map_or_else(|| Id::new("turn", 0), |prompt| prompt.id.clone());
    let work = Line::new(
        work_id,
        Entry::Work(WorkLine {
            worked: turn.worked,
            calls,
            failed_calls,
            failure: None,
            open,
        }),
    );
    let steps: Vec<Line> = if open {
        folded
            .iter()
            .map(|line| (*line).clone().as_step())
            .collect()
    } else {
        // A failed call stays in view under the fold.
        folded
            .iter()
            .filter(|line| is_failed_call(line))
            .map(|line| (*line).clone())
            .collect()
    };
    head.iter()
        .cloned()
        .chain([work])
        .chain(steps)
        .chain(kept.into_iter().cloned())
        .chain(lines.get(end..).unwrap_or_default().iter().cloned())
        .collect()
}

/// Whether `entry` folds into a settled turn's work line: thinking, tool
/// calls, sub-agents and the words between them, but nothing that still
/// needs the user.
const fn folds(entry: &Entry) -> bool {
    match entry {
        Entry::Thinking(_) | Entry::SubAgent(_) | Entry::SubAgentResult(_) | Entry::Answer(_) => {
            true
        }
        Entry::Tool(call) => !matches!(call.state, CallState::AwaitingApproval),
        // Approvals and Questions, waiting or resolved, and everything
        // else stay where they came.
        _ => false,
    }
}

fn is_failed_call(line: &Line) -> bool {
    matches!(&line.entry, Entry::Tool(call) if call.state.is_failed())
}
