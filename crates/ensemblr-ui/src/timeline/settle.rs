//! How a turn settles: once it ends, the work up to its last tool call
//! folds into one line, "Worked for 9s · 4 tool calls", that opens the
//! ledger in place. The rule is [`fold`], one for both apps:
//!
//! - The answer is what the agent said last, and it stays in view even
//!   when a tool call came after it.
//! - A long message stays in view where it came: an answer the agent made
//!   calls after, a report or a plan. Only its short notes between calls
//!   fold (ADR 0201).
//! - Sub-agent cards and answered Questions stay in view: they record work
//!   and decisions.
//! - What still needs the user never folds. A failed call stays visible:
//!   the work line counts the calls that failed, and names the one that
//!   mattered, the last call when nothing was said after it.
//!
//! [`fold`] works on [`Part`]s, so an app that folds its own history, as
//! Concierge does from its daemon's items, follows the same rule as one
//! that hands the module whole turns through [`settle`].

use gpui::SharedString;

use super::model::{Approval, CallState, Entry, Id, Line, Turn, TurnState, WorkLine};

/// What the rule needs to know of one entry of a settled turn, after its
/// prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The agent's words: the turn's answer when they are its last. Build
    /// it with [`Part::said`].
    Said {
        /// Whether they run past a short note: a long message never folds.
        long: bool,
    },
    /// A tool call, and whether it failed. A refused call didn't.
    Call {
        /// Whether it failed.
        failed: bool,
    },
    /// Stays in view where it came: a sub-agent's card, answered Questions,
    /// what waits for the user, a failure.
    Kept,
    /// Anything else: it folds when it came before the last call.
    Other,
}

/// How a settled turn's parts fold, by their positions in the parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folded {
    /// What folds behind the work line, in order; empty when the turn made
    /// no call, and then no work line shows.
    pub work: Vec<usize>,
    /// What stays in view under the work line, in order: what the work kept
    /// in view, then the answer and what came after the last call.
    pub shown: Vec<usize>,
    /// The answer: what the agent said last.
    pub answer: Option<usize>,
    /// How many calls folded.
    pub calls: usize,
    /// How many of them failed.
    pub failed_calls: usize,
    /// The last call, when it failed and nothing was said after it: the
    /// failure that mattered.
    pub failed_last: Option<usize>,
}

/// How a settled turn made of `parts` folds.
#[must_use]
pub fn fold(parts: &[Part]) -> Folded {
    let said = |at: &usize| matches!(parts.get(*at), Some(Part::Said { .. }));
    let answer = (0..parts.len()).rev().find(said);
    let Some(last_call) = parts
        .iter()
        .rposition(|part| matches!(part, Part::Call { .. }))
    else {
        return Folded {
            shown: (0..parts.len()).collect(),
            answer,
            ..Folded::default()
        };
    };
    let answered = answer.is_some_and(|at| at > last_call);
    // What the agent said last stays out of the fold, even before a call,
    // and so does a long message.
    let kept = |at: &usize| {
        Some(*at) == answer
            || matches!(parts.get(*at), Some(Part::Kept | Part::Said { long: true }))
    };
    let (shown_early, work): (Vec<usize>, Vec<usize>) = (0..=last_call).partition(kept);
    let (moved, kept_early): (Vec<usize>, Vec<usize>) =
        shown_early.into_iter().partition(|at| Some(*at) == answer);
    let calls: Vec<Part> = work
        .iter()
        .filter_map(|&at| parts.get(at).copied())
        .collect();
    Folded {
        calls: calls
            .iter()
            .filter(|part| matches!(part, Part::Call { .. }))
            .count(),
        failed_calls: calls
            .iter()
            .filter(|part| matches!(part, Part::Call { failed: true }))
            .count(),
        failed_last: (!answered && parts.get(last_call) == Some(&Part::Call { failed: true }))
            .then_some(last_call),
        work,
        shown: kept_early
            .into_iter()
            .chain(moved)
            .chain(last_call + 1..parts.len())
            .collect(),
        answer,
    }
}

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
    let (head, body) = lines.split_at(start);
    let parts: Vec<Part> = body.iter().map(|line| Part::of(&line.entry)).collect();
    let folded = fold(&parts);
    if folded.work.is_empty() {
        return lines.clone();
    }
    let at = |at: &usize| body.get(*at).cloned();
    let work = Line::new(
        head.first()
            .map_or_else(|| Id::new("turn", 0), |prompt| prompt.id.clone()),
        Entry::Work(WorkLine {
            worked: turn.worked,
            calls: folded.calls,
            failed_calls: folded.failed_calls,
            failure: folded
                .failed_last
                .and_then(|at| body.get(at))
                .and_then(failure),
            open,
        }),
    );
    let steps = folded
        .work
        .iter()
        .filter(|_| open)
        .filter_map(at)
        .map(Line::as_step);
    head.iter()
        .cloned()
        .chain([work])
        .chain(steps)
        .chain(folded.shown.iter().filter_map(at))
        .collect()
}

/// The most a short note runs to, in characters. The agent's notes between
/// calls are one line well under it; its messages to the user pass it or
/// take more than one line (ADR 0201).
const NOTE_CHARS: usize = 280;

impl Part {
    /// What the rule needs to know of `entry`: an app that lays its own
    /// rows out folds them by this, so both apps fold one way.
    #[must_use]
    pub fn of(entry: &Entry) -> Self {
        part(entry)
    }

    /// The agent's words `text`: long when they take more than one line or
    /// run past a short note's length.
    #[must_use]
    pub fn said(text: &str) -> Self {
        let text = text.trim();
        Self::Said {
            long: text.contains('\n') || text.chars().count() > NOTE_CHARS,
        }
    }
}

/// What the rule needs to know of `entry`.
fn part(entry: &Entry) -> Part {
    match entry {
        Entry::Answer(answer) => Part::said(&answer.markdown),
        Entry::Tool(call) => match call.state {
            CallState::AwaitingApproval => Part::Kept,
            CallState::Failed { .. } => Part::Call { failed: true },
            _ => Part::Call { failed: false },
        },
        Entry::Thinking(_)
        | Entry::Printed(_)
        | Entry::Tasks(_)
        | Entry::Checkpoint(_)
        | Entry::Notice(_)
        | Entry::Loading
        | Entry::Work(_)
        | Entry::Approval(Approval::Resolved { .. }) => Part::Other,
        // Sub-agents, Questions, a waiting approval, failures, changes and
        // what the app draws itself stay where they came.
        _ => Part::Kept,
    }
}

/// Why the failed call on `line` failed, for the work line.
fn failure(line: &Line) -> Option<SharedString> {
    let Entry::Tool(call) = &line.entry else {
        return None;
    };
    let CallState::Failed { reason } = &call.state else {
        return None;
    };
    Some(
        reason
            .clone()
            .unwrap_or_else(|| format!("{} failed", call.verb).into()),
    )
}
