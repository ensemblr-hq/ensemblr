//! The column's spacing, from the shared scale (`crate::space`): 24 above
//! each prompt, so turns read as blocks; 12 between entries of different
//! kinds; none inside a run of one-line entries, whose lines stack flush and
//! whose durations form one right edge. An opened ledger's rows hang flush
//! from its head too, but words among them keep their 12, so a sentence
//! between calls reads as its own beat. Compact notices (a task's start,
//! its end, a goal's change) stack flush with each other, so a run of them
//! reads at the pitch of one row; the usual room goes before and after the
//! run.

use super::model::{Entry, Line};
use crate::space;

/// The room above the first line.
pub const TOP: f32 = space::PAGE;

/// The room above a prompt, and between a failure row and its neighbours.
pub const TURN: f32 = space::PAGE;

/// The room between entries of different kinds.
pub const BETWEEN: f32 = space::STACK;

/// The room above `this`, which follows `before` (`None` for the first
/// line).
#[must_use]
pub fn gap_above(before: Option<&Line>, this: &Line) -> f32 {
    let Some(before) = before else {
        return TOP;
    };
    if matches!(this.entry, Entry::Prompt(_))
        || matches!(this.entry, Entry::Failure(_))
        || matches!(before.entry, Entry::Failure(_))
    {
        return TURN;
    }
    // An opened ledger's rows hang from their head with no gap; words
    // among them keep their room.
    if this.step && (before.step || opens_ledger(&before.entry)) {
        return if is_words(&before.entry) || is_words(&this.entry) {
            BETWEEN
        } else {
            0.
        };
    }
    // Sub-agents started together share one frame.
    if matches!(&before.entry, Entry::SubAgent(card) if card.stacked)
        && matches!(this.entry, Entry::SubAgent(_))
    {
        return 0.;
    }
    if before.compact && this.compact {
        return 0.;
    }
    if before.entry.is_one_line() && this.entry.is_one_line() && before.step == this.step {
        return 0.;
    }
    BETWEEN
}

/// Whether `entry` heads a ledger its steps hang from once opened.
const fn opens_ledger(entry: &Entry) -> bool {
    matches!(entry, Entry::Work(_) | Entry::SubAgent(_))
}

/// Whether `entry` is words, the agent's or a command's, rather than a row.
const fn is_words(entry: &Entry) -> bool {
    matches!(entry, Entry::Answer(_) | Entry::Printed(_))
}
