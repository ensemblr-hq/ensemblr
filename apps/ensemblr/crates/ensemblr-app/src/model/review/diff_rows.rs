//! The code surface's rows (plan §3.2): `ensemblr_core::review::rows` for
//! a diff, unified or paired for split, with File mode's whole file, the
//! gaps the user opened, each long line cut into pieces when wrap is on,
//! and the comment threads and the composer under the line they belong
//! to. A file that isn't a diff is one row a line. The rows say which
//! lines they draw; drawing the text is the view's, for the rows on
//! screen only.

use std::collections::BTreeMap;
use std::ops::Range;

use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::hunks::HunkSpan;
use ensemblr_core::review::rows::{self, CONTEXT, Cell, Expanded, FILE_MODE, Row, SplitRow};

use super::text::{Drawn, Lines, segments};

/// What a line row draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A line both sides have.
    Context,
    /// A line the old side has.
    Removed,
    /// A line the new side has.
    Added,
    /// A file's line, not a diff's.
    Plain,
}

/// One side's line in a split row, or the line of a unified one, and
/// which piece of it a wrapped row draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Piece {
    /// What it draws.
    pub(crate) kind: Kind,
    /// Its line, 0-based, on its side.
    pub(crate) line: u32,
    /// The drawn bytes this row shows, with wrap on; all of them off.
    pub(crate) cut: Option<Range<usize>>,
    /// It is the line's first piece: the gutter shows its number.
    pub(crate) first: bool,
}

/// A comment thread a row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Note {
    /// One of Ensemblr's, by its index in the review's comments.
    Local(usize),
    /// One of GitHub's, by its index in the review's GitHub threads.
    Github(usize),
}

/// One row of the code surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DiffRow {
    /// A unified row: the old line, the new one, or both.
    Line {
        /// The old side's line.
        old: Option<u32>,
        /// The new side's line.
        new: Option<u32>,
        /// What it draws: the new side's piece, else the old side's.
        piece: Piece,
    },
    /// A split row: old on the left, new on the right.
    Split {
        /// The old side's piece.
        left: Option<Piece>,
        /// The new side's piece.
        right: Option<Piece>,
    },
    /// Lines not shown, which open 20 at a time or all.
    Gap {
        /// The old side's.
        old: Range<u32>,
        /// The new side's.
        new: Range<u32>,
        /// Which gap of the diff it is, for [`Expanded`].
        key: u32,
    },
    /// A thread under its line, or at the top for the whole file.
    Thread(Note),
    /// The comment being written, on a line or on the file.
    Composer {
        /// Its side.
        side: Side,
        /// Its line; `None` for the file.
        line: Option<u32>,
    },
}

/// The texts the rows index into.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Texts<'a> {
    /// The old side's, if it has one.
    pub(crate) old: Option<&'a Lines>,
    /// The new side's, if it has one.
    pub(crate) new: Option<&'a Lines>,
}

/// How the rows are laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Layout {
    /// Old and new side by side.
    pub(crate) split: bool,
    /// File mode: every line, no gaps.
    pub(crate) whole: bool,
    /// Wrap at this many columns a side; off with `None`.
    pub(crate) wrap: Option<u32>,
    /// Hidden characters drawn: they take columns too.
    pub(crate) hidden: bool,
}

/// The threads and the composer, by where they sit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Notes {
    /// Under a line of the old side.
    pub(crate) old: BTreeMap<u32, Vec<Note>>,
    /// Under a line of the new side.
    pub(crate) new: BTreeMap<u32, Vec<Note>>,
    /// On the whole file: at the top.
    pub(crate) file: Vec<Note>,
    /// The composer, when one is open.
    pub(crate) composer: Option<(Side, Option<u32>)>,
}

/// A diff's rows: `hunks` between `texts`, laid out as `layout` says,
/// with `expanded` gaps open and `notes` under their lines.
pub(crate) fn diff(
    hunks: &[HunkSpan],
    texts: Texts<'_>,
    layout: Layout,
    expanded: &Expanded,
    notes: &Notes,
) -> Vec<DiffRow> {
    let old_len = texts.old.map_or(0, Lines::len);
    let new_len = texts.new.map_or(0, Lines::len);
    let context = if layout.whole { FILE_MODE } else { CONTEXT };
    // A truncated side's text stops early: its hunks may name lines it
    // doesn't hold, which the header's notice speaks for.
    let hunks: Vec<HunkSpan> = hunks
        .iter()
        .filter(|hunk| hunk.old.end <= old_len && hunk.new.end <= new_len)
        .cloned()
        .collect();
    let unified = rows::unified(&hunks, old_len, new_len, context, expanded);
    let keys = gap_keys(&hunks, old_len, new_len, context, expanded);
    let mut out = Vec::with_capacity(unified.len() + 8);
    file_notes(notes, &mut out);
    let mut builder = Builder {
        texts,
        layout,
        notes,
        out,
    };
    if layout.split {
        for row in rows::split(&unified) {
            builder.split(&row, &keys);
        }
    } else {
        for row in &unified {
            builder.unified(row, &keys);
        }
    }
    builder.out
}

/// A file's rows: one a line of `lines`, `notes` on the new side.
pub(crate) fn file(lines: &Lines, layout: Layout, notes: &Notes) -> Vec<DiffRow> {
    let mut out = Vec::with_capacity(usize::try_from(lines.len()).unwrap_or(0) + 4);
    file_notes(notes, &mut out);
    let mut builder = Builder {
        texts: Texts {
            old: None,
            new: Some(lines),
        },
        layout,
        notes,
        out,
    };
    for line in 0..lines.len() {
        builder.pieces(Kind::Plain, Side::New, line, |piece| DiffRow::Line {
            old: None,
            new: Some(line),
            piece,
        });
        builder.under(Side::New, line);
    }
    builder.out
}

fn file_notes(notes: &Notes, out: &mut Vec<DiffRow>) {
    out.extend(notes.file.iter().copied().map(DiffRow::Thread));
    if let Some((side, None)) = notes.composer {
        out.push(DiffRow::Composer { side, line: None });
    }
}

impl Notes {
    /// The threads under `side`'s lines.
    pub(crate) const fn of(&self, side: Side) -> &BTreeMap<u32, Vec<Note>> {
        match side {
            Side::Old => &self.old,
            Side::New => &self.new,
        }
    }
}

/// Each gap's key: where it starts with nothing opened, so it keeps its
/// key as the user opens it.
fn gap_keys(
    hunks: &[HunkSpan],
    old_len: u32,
    new_len: u32,
    context: u32,
    expanded: &Expanded,
) -> Vec<Range<u32>> {
    if expanded.gaps.is_empty() {
        return Vec::new();
    }
    rows::unified(hunks, old_len, new_len, context, &Expanded::default())
        .into_iter()
        .filter_map(|row| match row {
            Row::Gap { old, .. } => Some(old),
            _ => None,
        })
        .collect()
}

/// The key of a gap that now covers `old`.
fn key_of(keys: &[Range<u32>], old: &Range<u32>) -> u32 {
    keys.iter()
        .find(|gap| gap.start <= old.start && old.end <= gap.end.max(gap.start + 1))
        .map_or(old.start, |gap| gap.start)
}

/// Lays rows out into `out`.
struct Builder<'a> {
    texts: Texts<'a>,
    layout: Layout,
    notes: &'a Notes,
    out: Vec<DiffRow>,
}

impl Builder<'_> {
    fn unified(&mut self, row: &Row, keys: &[Range<u32>]) {
        match row {
            Row::Context { old, new } => {
                let (old, new) = (*old, *new);
                self.pieces(Kind::Context, Side::New, new, |piece| DiffRow::Line {
                    old: Some(old),
                    new: Some(new),
                    piece,
                });
                self.under(Side::Old, old);
                self.under(Side::New, new);
            }
            Row::Removed { old } => {
                let old = *old;
                self.pieces(Kind::Removed, Side::Old, old, |piece| DiffRow::Line {
                    old: Some(old),
                    new: None,
                    piece,
                });
                self.under(Side::Old, old);
            }
            Row::Added { new } => {
                let new = *new;
                self.pieces(Kind::Added, Side::New, new, |piece| DiffRow::Line {
                    old: None,
                    new: Some(new),
                    piece,
                });
                self.under(Side::New, new);
            }
            Row::Gap { old, new } => self.gap(old, new, keys),
        }
    }

    fn split(&mut self, row: &SplitRow, keys: &[Range<u32>]) {
        match row {
            SplitRow::Gap { old, new } => self.gap(old, new, keys),
            SplitRow::Lines { left, right } => {
                let left = left.map(cell_of);
                let right = right.map(cell_of);
                let lefts =
                    left.map_or_else(Vec::new, |(kind, line)| self.cut(kind, Side::Old, line));
                let rights =
                    right.map_or_else(Vec::new, |(kind, line)| self.cut(kind, Side::New, line));
                for index in 0..lefts.len().max(rights.len()) {
                    self.out.push(DiffRow::Split {
                        left: lefts.get(index).cloned(),
                        right: rights.get(index).cloned(),
                    });
                }
                if let Some((_, line)) = left {
                    self.under(Side::Old, line);
                }
                if let Some((_, line)) = right {
                    self.under(Side::New, line);
                }
            }
        }
    }

    fn gap(&mut self, old: &Range<u32>, new: &Range<u32>, keys: &[Range<u32>]) {
        self.out.push(DiffRow::Gap {
            old: old.clone(),
            new: new.clone(),
            key: key_of(keys, old),
        });
        // A thread on a line the gap hides shows under the gap.
        for (side, range) in [(Side::Old, old), (Side::New, new)] {
            for line in self
                .notes
                .of(side)
                .range(range.clone())
                .map(|(line, _)| *line)
                .collect::<Vec<u32>>()
            {
                self.under(side, line);
            }
        }
    }

    /// `kind`'s line `line` of `side`, a row a piece.
    fn pieces(&mut self, kind: Kind, side: Side, line: u32, row: impl Fn(Piece) -> DiffRow) {
        for piece in self.cut(kind, side, line) {
            self.out.push(row(piece));
        }
    }

    /// Line `line` of `side` as pieces: one without wrap.
    fn cut(&self, kind: Kind, side: Side, line: u32) -> Vec<Piece> {
        let whole = Piece {
            kind,
            line,
            cut: None,
            first: true,
        };
        let (Some(columns), Some(lines)) = (self.layout.wrap, self.side(side)) else {
            return vec![whole];
        };
        let drawn = Drawn::of(
            lines.line(line),
            lines.ending(line),
            self.layout.hidden,
            u32::MAX,
        );
        if drawn.columns <= columns {
            return vec![whole];
        }
        segments(&drawn.text, columns)
            .into_iter()
            .enumerate()
            .map(|(index, cut)| Piece {
                kind,
                line,
                cut: Some(cut),
                first: index == 0,
            })
            .collect()
    }

    const fn side(&self, side: Side) -> Option<&Lines> {
        match side {
            Side::Old => self.texts.old,
            Side::New => self.texts.new,
        }
    }

    /// The threads and the composer under line `line` of `side`.
    fn under(&mut self, side: Side, line: u32) {
        if let Some(notes) = self.notes.of(side).get(&line) {
            self.out.extend(notes.iter().copied().map(DiffRow::Thread));
        }
        if self.notes.composer == Some((side, Some(line))) {
            self.out.push(DiffRow::Composer {
                side,
                line: Some(line),
            });
        }
    }
}

const fn cell_of(cell: Cell) -> (Kind, u32) {
    match cell {
        Cell::Context(line) => (Kind::Context, line),
        Cell::Removed(line) => (Kind::Removed, line),
        Cell::Added(line) => (Kind::Added, line),
    }
}

/// The lines `row` stands for, the new side's first: none for a thread or
/// the composer.
fn lines_of(row: &DiffRow) -> impl Iterator<Item = (Side, u32)> {
    let (new, old) = match row {
        DiffRow::Line { old, new, .. } => (*new, *old),
        DiffRow::Split { left, right } => (
            right.as_ref().map(|piece| piece.line),
            left.as_ref().map(|piece| piece.line),
        ),
        DiffRow::Gap { old, new, .. } => (Some(new.start), Some(old.start)),
        _ => (None, None),
    };
    [
        new.map(|line| (Side::New, line)),
        old.map(|line| (Side::Old, line)),
    ]
    .into_iter()
    .flatten()
}

/// Returns the line `row` is known by, the new side's first: what keeps the
/// scroll when the rows are laid out again.
pub(crate) fn anchor(row: &DiffRow) -> Option<(Side, u32)> {
    lines_of(row).next()
}

/// The first row at or after `from` that stands for a line, as
/// [`anchor`] says.
pub(crate) fn anchor_from(rows: &[DiffRow], from: usize) -> Option<(Side, u32)> {
    rows.iter().skip(from).find_map(anchor)
}

/// Returns where the row standing for `anchor` is now in `rows`: the first
/// with a line of that side at or past it, a split row's either side.
pub(crate) fn find(rows: &[DiffRow], anchor: (Side, u32)) -> Option<usize> {
    let (wanted, at) = anchor;
    rows.iter()
        .position(|row| lines_of(row).any(|(side, line)| side == wanted && line >= at))
}

/// Whether `row` draws a change.
const fn changes(row: &DiffRow) -> bool {
    match row {
        DiffRow::Line { piece, .. } => matches!(piece.kind, Kind::Removed | Kind::Added),
        DiffRow::Split { left, right } => {
            matches!(
                left,
                Some(Piece {
                    kind: Kind::Removed,
                    ..
                })
            ) || matches!(
                right,
                Some(Piece {
                    kind: Kind::Added,
                    ..
                })
            )
        }
        _ => false,
    }
}

/// The row of the next change after `from` (F7): the first row of a run of
/// changed rows.
pub(crate) fn next_change(rows: &[DiffRow], from: usize) -> Option<usize> {
    (from + 1..rows.len()).find(|&index| starts_change(rows, index))
}

/// The row of the change before `from` (⇧F7).
pub(crate) fn previous_change(rows: &[DiffRow], from: usize) -> Option<usize> {
    (0..from.min(rows.len()))
        .rev()
        .find(|&index| starts_change(rows, index))
}

/// Whether row `index` changes and the line row before it, past any
/// thread or composer under it, doesn't.
fn starts_change(rows: &[DiffRow], index: usize) -> bool {
    rows.get(index).is_some_and(changes)
        && rows
            .get(..index)
            .unwrap_or_default()
            .iter()
            .rev()
            .find(|row| !matches!(row, DiffRow::Thread(_) | DiffRow::Composer { .. }))
            .is_none_or(|before| !changes(before))
}

/// Returns what changed between the `old` and `new` rows of a list, for
/// `ListState::splice`: the range of old rows replaced and how many new rows
/// replace them. `None` when they are the same.
pub(crate) fn splice<T: PartialEq>(old: &[T], new: &[T]) -> Option<(Range<usize>, usize)> {
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    if prefix == old.len() && prefix == new.len() {
        return None;
    }
    let suffix = old
        .iter()
        .skip(prefix)
        .rev()
        .zip(new.iter().skip(prefix).rev())
        .take_while(|(a, b)| a == b)
        .count();
    Some((prefix..old.len() - suffix, new.len() - suffix - prefix))
}

/// The most columns a line of `lines` takes, near enough to bound the
/// sideways scroll: a tab counts as a whole stop, a wide character as two.
pub(crate) fn widest(lines: &Lines) -> u32 {
    (0..lines.len())
        .map(|line| {
            lines
                .line(line)
                .chars()
                .map(|character| {
                    u64::from(if character == '\t' {
                        super::text::TAB
                    } else {
                        super::text::width(character)
                    })
                })
                .sum::<u64>()
        })
        .max()
        .map_or(0, |widest| u32::try_from(widest).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::sync::Arc;

    use ensemblr_core::review::anchor::Side;
    use ensemblr_core::review::hunks::HunkSpan;
    use ensemblr_core::review::rows::{Expanded, GAP_STEP, Opened};

    use super::super::text::Lines;
    use super::{
        DiffRow, Kind, Layout, Note, Notes, Texts, anchor, diff, file, find, next_change,
        previous_change, splice, widest,
    };

    /// Lines `0..n`, each `line i`.
    fn text(n: u32) -> Lines {
        let body = (0..n).fold(String::new(), |mut body, line| {
            let _ = writeln!(body, "line {line}");
            body
        });
        Lines::new(Arc::from(body))
    }

    /// 60 old lines; line 30 changed, line 31 added.
    fn sample() -> (Lines, Lines, Vec<HunkSpan>) {
        (
            text(60),
            text(61),
            vec![HunkSpan {
                old: 30..31,
                new: 30..32,
            }],
        )
    }

    fn rows_of(layout: Layout, expanded: &Expanded, notes: &Notes) -> Vec<DiffRow> {
        let (old, new, hunks) = sample();
        diff(
            &hunks,
            Texts {
                old: Some(&old),
                new: Some(&new),
            },
            layout,
            expanded,
            notes,
        )
    }

    #[test]
    fn a_hunk_shows_with_its_context_between_two_gaps() {
        let rows = rows_of(Layout::default(), &Expanded::default(), &Notes::default());
        // Gap, 3 context, 1 removed, 2 added, 3 context, gap.
        assert_eq!(rows.len(), 11);
        assert!(matches!(rows[0], DiffRow::Gap { key: 0, .. }));
        assert!(
            matches!(&rows[4], DiffRow::Line { piece, old: Some(30), new: None } if piece.kind == Kind::Removed)
        );
        assert!(matches!(rows[10], DiffRow::Gap { .. }));
    }

    #[test]
    fn file_mode_shows_every_line() {
        let whole = Layout {
            whole: true,
            ..Layout::default()
        };
        let rows = rows_of(whole, &Expanded::default(), &Notes::default());
        assert!(!rows.iter().any(|row| matches!(row, DiffRow::Gap { .. })));
        assert_eq!(rows.len(), 62);
    }

    #[test]
    fn opening_a_gap_splices_only_its_rows_and_keeps_its_key() {
        let closed = rows_of(Layout::default(), &Expanded::default(), &Notes::default());
        let mut expanded = Expanded::default();
        expanded.gaps.insert(
            34,
            Opened {
                above: GAP_STEP,
                below: 0,
            },
        );
        let open = rows_of(Layout::default(), &expanded, &Notes::default());
        let (range, count) = splice(&closed, &open).unwrap();
        assert_eq!(range, 10..11);
        assert_eq!(count, usize::try_from(GAP_STEP).unwrap() + 1);
        assert!(matches!(open.last(), Some(DiffRow::Gap { key: 34, .. })));
    }

    #[test]
    fn a_removed_line_keeps_the_scroll_when_the_split_layout_pairs_it() {
        let unified = rows_of(Layout::default(), &Expanded::default(), &Notes::default());
        let removed = anchor(&unified[4]).unwrap();
        assert_eq!(removed, (Side::Old, 30));
        let split = Layout {
            split: true,
            ..Layout::default()
        };
        let rows = rows_of(split, &Expanded::default(), &Notes::default());
        assert_eq!(find(&rows, removed), Some(4));
    }

    #[test]
    fn split_pairs_the_change_and_wrap_cuts_long_lines() {
        let split = Layout {
            split: true,
            ..Layout::default()
        };
        let rows = rows_of(split, &Expanded::default(), &Notes::default());
        // Gap, 3 context, 2 paired, 3 context, gap.
        assert_eq!(rows.len(), 10);
        assert!(matches!(
            &rows[5],
            DiffRow::Split {
                left: None,
                right: Some(_)
            }
        ));
        let wrapped = Layout {
            wrap: Some(4),
            ..Layout::default()
        };
        let rows = rows_of(wrapped, &Expanded::default(), &Notes::default());
        // "line 30" is two pieces at four columns.
        let pieces = rows
            .iter()
            .filter(|row| {
                matches!(
                    row,
                    DiffRow::Line {
                        old: Some(30),
                        new: None,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(pieces, 2);
    }

    #[test]
    fn threads_and_the_composer_sit_under_their_line() {
        let notes = Notes {
            new: [(31, vec![Note::Local(0)])].into(),
            file: vec![Note::Github(0)],
            composer: Some((Side::New, Some(31))),
            ..Notes::default()
        };
        let rows = rows_of(Layout::default(), &Expanded::default(), &notes);
        assert_eq!(rows[0], DiffRow::Thread(Note::Github(0)));
        let at = rows
            .iter()
            .position(|row| matches!(row, DiffRow::Line { new: Some(31), .. }))
            .unwrap();
        assert_eq!(rows[at + 1], DiffRow::Thread(Note::Local(0)));
        assert!(matches!(
            rows[at + 2],
            DiffRow::Composer { line: Some(31), .. }
        ));
    }

    #[test]
    fn the_scroll_anchor_finds_its_line_again() {
        let closed = rows_of(Layout::default(), &Expanded::default(), &Notes::default());
        let anchor = anchor(&closed[7]).unwrap();
        let whole = rows_of(
            Layout {
                whole: true,
                ..Layout::default()
            },
            &Expanded::default(),
            &Notes::default(),
        );
        let index = find(&whole, anchor).unwrap();
        assert_eq!(super::anchor(&whole[index]), Some(anchor));
    }

    #[test]
    fn f7_moves_between_changes() {
        let rows = rows_of(Layout::default(), &Expanded::default(), &Notes::default());
        assert_eq!(next_change(&rows, 0), Some(4));
        assert_eq!(next_change(&rows, 4), None);
        assert_eq!(previous_change(&rows, 9), Some(4));
    }

    #[test]
    fn f7_stops_at_a_change_under_a_thread_on_the_line_above() {
        let mut notes = Notes::default();
        notes.new.insert(29, vec![Note::Local(0)]);
        let rows = rows_of(Layout::default(), &Expanded::default(), &notes);
        assert_eq!(rows[4], DiffRow::Thread(Note::Local(0)));
        assert_eq!(next_change(&rows, 0), Some(5));
        assert_eq!(next_change(&rows, 5), None);
    }

    #[test]
    fn a_file_is_a_row_a_line_and_its_width_bounds_the_scroll() {
        let lines = Lines::new(Arc::from("a\n\tbb\n"));
        let rows = file(&lines, Layout::default(), &Notes::default());
        assert_eq!(rows.len(), 2);
        assert_eq!(widest(&lines), 6);
    }

    #[test]
    fn a_wide_character_takes_two_columns_of_the_scroll() {
        let lines = Lines::new(Arc::from("ab\n日本語\n"));
        assert_eq!(widest(&lines), 6);
    }
}
