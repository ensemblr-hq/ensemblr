//! A diff's rows: the hunks with their context, unified or paired for a
//! split view (Builder A writes them; the app draws them, and the daemon
//! writes an agent's patch text from the same rows). File mode is the
//! whole file: a context of [`FILE_MODE`].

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
    let mut rows = Vec::new();
    let (mut old, mut new) = (0, 0);
    for (index, hunk) in hunks.iter().enumerate() {
        // Before the first hunk, context shows only below the unchanged run.
        let above = if index == 0 { 0 } else { context };
        let run = Run {
            old: old..hunk.old.start.max(old),
            new,
        };
        run.rows(&mut rows, (above, context), expanded);
        rows.extend(hunk.old.clone().map(|old| Row::Removed { old }));
        rows.extend(hunk.new.clone().map(|new| Row::Added { new }));
        (old, new) = (hunk.old.end, hunk.new.end);
    }
    // Lines both sides have run to the end of the shorter one.
    let len = old_len.saturating_sub(old).min(new_len.saturating_sub(new));
    // With no hunk, context has nothing to sit around; File mode still
    // shows every line.
    let above = if hunks.is_empty() && context != FILE_MODE {
        0
    } else {
        context
    };
    Run {
        old: old..old + len,
        new,
    }
    .rows(&mut rows, (above, 0), expanded);
    rows
}

/// A run of lines both sides have: `old` on the old side, from `new` on
/// the new.
struct Run {
    old: Range<u32>,
    new: u32,
}

impl Run {
    /// Its rows: `context.0` lines from its top and `context.1` from its
    /// bottom, a gap for the rest less what `expanded` opened of it.
    fn rows(&self, rows: &mut Vec<Row>, (top, bottom): (u32, u32), expanded: &Expanded) {
        let len = self.old.len_u32();
        let top = top.min(len);
        let bottom = bottom.min(len - top);
        let gap = self.old.start + top..self.old.end - bottom;
        let opened = expanded.gaps.get(&gap.start).copied().unwrap_or_default();
        let above = opened.above.min(gap.len_u32());
        let below = opened.below.min(gap.len_u32() - above);
        let hidden = gap.start + above..gap.end - below;
        self.context(rows, self.old.start..hidden.start);
        if !hidden.is_empty() {
            rows.push(Row::Gap {
                new: self.at(hidden.start)..self.at(hidden.end),
                old: hidden.clone(),
            });
        }
        self.context(rows, hidden.end..self.old.end);
    }

    fn context(&self, rows: &mut Vec<Row>, old: Range<u32>) {
        rows.extend(old.map(|old| Row::Context {
            old,
            new: self.at(old),
        }));
    }

    /// The new line of old line `old`.
    const fn at(&self, old: u32) -> u32 {
        self.new + (old - self.old.start)
    }
}

/// The length of a `u32` range, which `Range::len` doesn't give.
trait LenU32 {
    fn len_u32(&self) -> u32;
}

impl LenU32 for Range<u32> {
    fn len_u32(&self) -> u32 {
        self.end.saturating_sub(self.start)
    }
}

/// `rows`, paired for a split view.
#[must_use]
pub fn split(rows: &[Row]) -> Vec<SplitRow> {
    let mut paired = Vec::with_capacity(rows.len());
    let mut rest = rows;
    while let Some((row, after)) = rest.split_first() {
        match row {
            Row::Context { old, new } => {
                paired.push(SplitRow::Lines {
                    left: Some(Cell::Context(*old)),
                    right: Some(Cell::Context(*new)),
                });
                rest = after;
            }
            Row::Gap { old, new } => {
                paired.push(SplitRow::Gap {
                    old: old.clone(),
                    new: new.clone(),
                });
                rest = after;
            }
            Row::Removed { .. } | Row::Added { .. } => {
                let removed = rest
                    .iter()
                    .take_while(|row| matches!(row, Row::Removed { .. }))
                    .count();
                let (left, after) = rest.split_at_checked(removed).unwrap_or_default();
                let added = after
                    .iter()
                    .take_while(|row| matches!(row, Row::Added { .. }))
                    .count();
                let (right, after) = after.split_at_checked(added).unwrap_or_default();
                for pair in 0..removed.max(added) {
                    paired.push(SplitRow::Lines {
                        left: left.get(pair).and_then(cell),
                        right: right.get(pair).and_then(cell),
                    });
                }
                rest = after;
            }
        }
    }
    paired
}

/// A changed row's cell.
const fn cell(row: &Row) -> Option<Cell> {
    match row {
        Row::Removed { old } => Some(Cell::Removed(*old)),
        Row::Added { new } => Some(Cell::Added(*new)),
        Row::Context { .. } | Row::Gap { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::{CONTEXT, Cell, Expanded, FILE_MODE, Opened, Row, SplitRow, split, unified};
    use crate::review::hunks::HunkSpan;

    fn hunk(old: Range<u32>, new: Range<u32>) -> HunkSpan {
        HunkSpan { old, new }
    }

    fn context(old: Range<u32>, shift: i64) -> Vec<Row> {
        old.map(|old| Row::Context {
            old,
            new: u32::try_from(i64::from(old) + shift).unwrap(),
        })
        .collect()
    }

    #[test]
    fn empty_files_have_no_rows() {
        assert_eq!(unified(&[], 0, 0, CONTEXT, &Expanded::default()), []);
        assert_eq!(split(&[]), []);
    }

    #[test]
    fn an_unchanged_file_is_one_gap_and_file_mode_shows_it_all() {
        assert_eq!(
            unified(&[], 5, 5, CONTEXT, &Expanded::default()),
            [Row::Gap {
                old: 0..5,
                new: 0..5
            }]
        );
        assert_eq!(
            unified(&[], 5, 5, FILE_MODE, &Expanded::default()),
            context(0..5, 0)
        );
    }

    #[test]
    fn an_insertion_at_line_zero_has_context_only_below() {
        let rows = unified(&[hunk(0..0, 0..2)], 10, 12, CONTEXT, &Expanded::default());

        let mut expected = vec![Row::Added { new: 0 }, Row::Added { new: 1 }];
        expected.extend(context(0..3, 2));
        expected.push(Row::Gap {
            old: 3..10,
            new: 5..12,
        });
        assert_eq!(rows, expected);
    }

    #[test]
    fn a_new_file_is_all_added_and_a_deleted_one_all_removed() {
        assert_eq!(
            unified(&[hunk(0..0, 0..2)], 0, 2, CONTEXT, &Expanded::default()),
            [Row::Added { new: 0 }, Row::Added { new: 1 }]
        );
        assert_eq!(
            unified(&[hunk(0..2, 0..0)], 2, 0, CONTEXT, &Expanded::default()),
            [Row::Removed { old: 0 }, Row::Removed { old: 1 }]
        );
    }

    #[test]
    fn hunks_whose_context_touches_merge_and_others_keep_a_gap() {
        // Changes at old lines 10 and 16: 5 unchanged lines between them,
        // fewer than twice the context, so they merge. A change at 30
        // leaves a gap after 16's context.
        let hunks = [
            hunk(10..11, 10..11),
            hunk(16..17, 16..17),
            hunk(30..31, 30..31),
        ];
        let rows = unified(&hunks, 40, 40, CONTEXT, &Expanded::default());

        let mut expected = vec![Row::Gap {
            old: 0..7,
            new: 0..7,
        }];
        expected.extend(context(7..10, 0));
        expected.extend([Row::Removed { old: 10 }, Row::Added { new: 10 }]);
        expected.extend(context(11..16, 0));
        expected.extend([Row::Removed { old: 16 }, Row::Added { new: 16 }]);
        expected.extend(context(17..20, 0));
        expected.push(Row::Gap {
            old: 20..27,
            new: 20..27,
        });
        expected.extend(context(27..30, 0));
        expected.extend([Row::Removed { old: 30 }, Row::Added { new: 30 }]);
        expected.extend(context(31..34, 0));
        expected.push(Row::Gap {
            old: 34..40,
            new: 34..40,
        });
        assert_eq!(rows, expected);
    }

    #[test]
    fn opened_gaps_show_lines_from_their_ends() {
        let hunks = [hunk(10..11, 10..12), hunk(40..41, 41..42)];
        // The gap between the hunks starts after the first's context, at
        // old 14; opening the trailing gap all of the way removes it.
        let expanded = Expanded {
            gaps: [
                (14, Opened { above: 2, below: 1 }),
                (
                    44,
                    Opened {
                        above: FILE_MODE,
                        below: 0,
                    },
                ),
            ]
            .into(),
        };
        let rows = unified(&hunks, 50, 51, CONTEXT, &expanded);

        let gaps: Vec<&Row> = rows
            .iter()
            .filter(|row| matches!(row, Row::Gap { .. }))
            .collect();
        assert_eq!(
            gaps,
            [
                &Row::Gap {
                    old: 0..7,
                    new: 0..7
                },
                &Row::Gap {
                    old: 16..36,
                    new: 17..37
                },
            ]
        );
        assert_eq!(rows.last(), Some(&Row::Context { old: 49, new: 50 }));
        assert!(rows.contains(&Row::Context { old: 15, new: 16 }));
        assert!(rows.contains(&Row::Context { old: 36, new: 37 }));
    }

    #[test]
    fn split_pairs_a_hunks_removed_lines_with_its_added_ones() {
        let rows = [
            Row::Context { old: 0, new: 0 },
            Row::Removed { old: 1 },
            Row::Removed { old: 2 },
            Row::Added { new: 1 },
            Row::Context { old: 3, new: 2 },
            Row::Added { new: 3 },
            Row::Gap {
                old: 4..9,
                new: 4..9,
            },
        ];

        assert_eq!(
            split(&rows),
            [
                SplitRow::Lines {
                    left: Some(Cell::Context(0)),
                    right: Some(Cell::Context(0))
                },
                SplitRow::Lines {
                    left: Some(Cell::Removed(1)),
                    right: Some(Cell::Added(1))
                },
                SplitRow::Lines {
                    left: Some(Cell::Removed(2)),
                    right: None
                },
                SplitRow::Lines {
                    left: Some(Cell::Context(3)),
                    right: Some(Cell::Context(2))
                },
                SplitRow::Lines {
                    left: None,
                    right: Some(Cell::Added(3))
                },
                SplitRow::Gap {
                    old: 4..9,
                    new: 4..9
                },
            ]
        );
    }
}
