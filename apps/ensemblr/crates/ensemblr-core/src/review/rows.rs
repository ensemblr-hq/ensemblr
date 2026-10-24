//! A diff's rows: the hunks with their context, unified or paired for a
//! split view (Builder A writes them; the app draws them, and the daemon
//! writes an agent's patch text from the same rows). File mode is the
//! whole file: a context of [`FILE_MODE`].
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder A writes the rows; delete this with the last stub"
)]

use std::collections::BTreeMap;
use std::ops::Range;

use super::hunks::HunkSpan;

/// The context a diff shows around each hunk, in lines.
pub const CONTEXT: u32 = 3;

/// File mode's context: every line.
pub const FILE_MODE: u32 = u32::MAX;

/// How many lines a gap's "↑" and "↓" open at a time.
pub const GAP_STEP: u32 = 20;

/// One row of a unified diff. Line numbers are 0-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// A line both sides have.
    Context {
        /// Its old line.
        old: u32,
        /// Its new line.
        new: u32,
    },
    /// A line only the old side has.
    Removed {
        /// Its line.
        old: u32,
    },
    /// A line only the new side has.
    Added {
        /// Its line.
        new: u32,
    },
    /// Lines both sides have that aren't shown, between hunks or at an end.
    Gap {
        /// The old side's.
        old: Range<u32>,
        /// The new side's.
        new: Range<u32>,
    },
}

/// How much of one gap the user opened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Opened {
    /// Lines shown from its top.
    pub above: u32,
    /// Lines shown from its bottom.
    pub below: u32,
}

/// The gaps the user opened, by the old line their gap starts at. A gap
/// opened "all" has [`FILE_MODE`] above.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expanded {
    /// The opened gaps.
    pub gaps: BTreeMap<u32, Opened>,
}

/// One side of a split row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// A line both sides have, at this line of the cell's side.
    Context(u32),
    /// A removed line (the left side).
    Removed(u32),
    /// An added line (the right side).
    Added(u32),
}

/// One row of a split diff: old on the left, new on the right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitRow {
    /// A line on either side, or both. A removed line pairs with the added
    /// line at the same place in its hunk; the longer side's rest pairs with
    /// nothing.
    Lines {
        /// The old side's.
        left: Option<Cell>,
        /// The new side's.
        right: Option<Cell>,
    },
    /// A gap, across both sides.
    Gap {
        /// The old side's.
        old: Range<u32>,
        /// The new side's.
        new: Range<u32>,
    },
}

/// The unified rows of a diff whose sides have `old_len` and `new_len`
/// lines: each hunk with `context` lines around it, hunks whose context
/// touches merged, gaps between them less what `expanded` opened.
#[must_use]
pub fn unified(
    hunks: &[HunkSpan],
    old_len: u32,
    new_len: u32,
    context: u32,
    expanded: &Expanded,
) -> Vec<Row> {
    unimplemented!("{hunks:?} {old_len} {new_len} {context} {expanded:?}")
}

/// `rows`, paired for a split view.
#[must_use]
pub fn split(rows: &[Row]) -> Vec<SplitRow> {
    unimplemented!("{rows:?}")
}
