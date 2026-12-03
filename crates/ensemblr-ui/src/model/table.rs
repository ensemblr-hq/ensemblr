//! A Markdown table in Claude's text, as plain data, and how its columns
//! share the width of the box it is drawn in. Pure: `markdown::table`
//! parses the table, measures its words with the real text style and draws
//! it.
//!
//! A table is never wider than its box, the reading column (ADR 0135). A
//! short column, such as a rating, a price or a count, keeps its cells on
//! one line while the columns of prose can still wrap; no column is
//! narrower than its longest word, unless that word is longer than
//! [`WORD_FLOOR_MAX`]; and the table wraps its columns between words before
//! it scrolls sideways in its own box.

/// The widest a column's floor gets, in pixels: a word wider than this, such
/// as a long address or a hash, may break when the table is short of room,
/// rather than hold every other column to its longest word or scroll.
pub(crate) const WORD_FLOOR_MAX: f32 = 160.;

/// The widest a short column's widest cell is, in pixels, padding and
/// divider included: a rating such as "4.7★ (10), 8 left", a price, a count
/// or a date. Such a column keeps its cells on one line until the columns of
/// prose beside it are down to their longest words.
pub(crate) const SHORT_MAX: f32 = 140.;

mod inline;

/// A Markdown table: its rows, the header first, and how each column is
/// aligned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Table {
    /// Every column's alignment, from the delimiter row.
    pub(crate) align: Vec<Align>,
    /// The rows, the header first. A row still streaming in may be short.
    pub(crate) rows: Vec<Vec<Cell>>,
    /// The table as Markdown on its own, built from its cells, which "Copy
    /// table" copies. Not its source, which may sit in a quote or a list.
    pub(crate) markdown: String,
}

impl Table {
    /// The table of `rows`, the header first, with columns aligned as
    /// `align` says.
    pub(crate) fn new(align: Vec<Align>, rows: Vec<Vec<Cell>>) -> Self {
        let mut table = Self {
            align,
            rows,
            markdown: String::new(),
        };
        table.markdown = table.to_markdown();
        table
    }

    /// The table as Markdown: its header, the row that aligns the columns,
    /// and the rest, each cell as it was written and a short row filled out
    /// with empty cells.
    fn to_markdown(&self) -> String {
        let columns = self.columns();
        let line = |cells: Vec<&str>| format!("| {} |", cells.join(" | "));
        let align = (0..columns).map(|column| match self.align.get(column) {
            Some(Align::Center) => ":---:",
            Some(Align::Right) => "---:",
            Some(Align::Left) | None => "---",
        });
        let mut lines = Vec::with_capacity(self.rows.len() + 1);
        for (index, row) in self.rows.iter().enumerate() {
            lines.push(line(
                (0..columns)
                    .map(|column| row.get(column).map_or("", |cell| cell.source.as_str()))
                    .collect(),
            ));
            if index == 0 {
                lines.push(line(align.clone().collect()));
            }
        }
        lines.join("\n")
    }

    /// How many columns the table has: as many as its longest row.
    pub(crate) fn columns(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// The table as text: a line per row, its cells separated by tabs.
    pub(crate) fn text(&self) -> String {
        self.rows
            .iter()
            .map(|row| row.iter().map(Cell::text).collect::<Vec<_>>().join("\t"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// How a column's cells are aligned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// One cell: its Markdown as the table has it, and its text in runs of one
/// style, which its width is measured from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cell {
    /// What is between the cell's pipes, a pipe in it escaped as `\|`.
    pub(crate) source: String,
    pub(crate) runs: Vec<Run>,
}

impl Cell {
    /// The Markdown the cell is drawn from: its source as inline text, which
    /// is what a cell is, however it begins.
    pub(crate) fn markdown(&self) -> String {
        inline::inline(&self.source)
    }

    /// The cell's text, without its Markdown.
    pub(crate) fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }
}

/// A stretch of a cell's text drawn in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) text: String,
    pub(crate) look: Look,
}

/// The style of a run, as far as it changes the run's width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Look {
    pub(crate) strong: bool,
    pub(crate) emphasis: bool,
    pub(crate) code: bool,
}

/// The words in `runs`, each as the pieces of runs it is made of: a word in
/// bold that runs on in plain text is one word of two pieces. Text breaks
/// into words at whitespace, which is where a line wraps.
pub(crate) fn words(runs: &[Run]) -> Vec<Vec<Run>> {
    let mut words = Vec::new();
    let mut word: Vec<Run> = Vec::new();
    for run in runs {
        let mut piece = String::new();
        for character in run.text.chars() {
            if character.is_whitespace() {
                if !piece.is_empty() {
                    word.push(Run {
                        text: std::mem::take(&mut piece),
                        look: run.look,
                    });
                }
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            } else {
                piece.push(character);
            }
        }
        if !piece.is_empty() {
            word.push(Run {
                text: piece,
                look: run.look,
            });
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// What a column's cells need, in pixels, with the cell's padding and
/// divider.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ColumnNeeds {
    /// Its longest word: any narrower and that word breaks.
    pub(crate) word: f32,
    /// Its widest cell on one line: any wider and the column is wider than
    /// its text.
    pub(crate) cell: f32,
}

/// How wide each column is drawn, and whether the table is wider than its
/// box and scrolls.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ColumnWidths {
    pub(crate) widths: Vec<f32>,
    pub(crate) scrolls: bool,
}

impl ColumnWidths {
    /// The width of the whole table.
    pub(crate) fn total(&self) -> f32 {
        self.widths.iter().sum()
    }
}

/// How wide the fade over a scrolling table's right edge is, for columns
/// `widths` wide scrolled by `scrolled` in a view `view` wide: from the
/// right edge of the last column wholly in view to the view's edge, so the
/// table reads as cut on a column edge, not mid-glyph. At least `least`,
/// and at most half the view, so a column wider than that is still read.
pub(crate) fn edge_fade(widths: &[f32], scrolled: f32, view: f32, least: f32) -> f32 {
    let right = scrolled + view;
    let last_whole = widths
        .iter()
        .scan(0., |edge, width| {
            *edge += width;
            Some(*edge)
        })
        .filter(|edge| *edge > scrolled && *edge <= right + 0.5)
        .last()
        .unwrap_or(scrolled);
    (right - last_whole).max(least).min((view / 2.).max(least))
}

/// How `columns` share `available` pixels, the inside of the table's box.
///
/// With room for every cell on one line, each column takes its widest cell
/// and the room left over is shared in proportion to them, so the table
/// fills its box. With less, the widest columns wrap between words, all down
/// to one common width, while narrower ones keep their full width: wrapping
/// every column by the same share would push the last word of a column that
/// nearly fits onto a line of its own. A short column, its widest cell no
/// more than [`SHORT_MAX`], keeps that cell's width until the others are at
/// their floors; only then do the short ones wrap too. No column goes below
/// its floor, its longest word or `word_max` if that is less, so only a word
/// longer than `word_max` ever breaks. Unless it scrolls, the columns add up
/// to `available`.
///
/// Below the floors the table scrolls, and since it no longer has to fit,
/// a short column keeps its line and any other column is as wide as its
/// widest cell up to `word_max`, so a name doesn't stack a word to a line.
pub(crate) fn column_widths(
    columns: &[ColumnNeeds],
    available: f32,
    word_max: f32,
) -> ColumnWidths {
    let cells: Vec<f32> = columns
        .iter()
        .map(|column| column.cell.max(column.word).max(0.))
        .collect();
    let floors: Vec<f32> = columns
        .iter()
        .zip(&cells)
        .map(|(column, cell)| column.word.min(word_max).clamp(0., *cell))
        .collect();
    // The floors with every short column kept on one line.
    let kept: Vec<f32> = cells
        .iter()
        .zip(&floors)
        .map(|(cell, floor)| if *cell <= SHORT_MAX { *cell } else { *floor })
        .collect();
    let available = available.max(0.);
    let fits = |widths: &[f32]| widths.iter().sum::<f32>() <= available;
    let widths = if fits(&cells) {
        share_out(&cells, available)
    } else if fits(&kept) {
        level(&kept, &cells, available)
    } else if fits(&floors) {
        // The long columns are at their floors, where `kept` holds them too;
        // the short ones wrap, the widest first.
        level(&floors, &kept, available)
    } else {
        let widths = cells
            .iter()
            .zip(&kept)
            .map(|(cell, kept)| kept.max(cell.min(word_max)))
            .collect();
        return ColumnWidths {
            widths,
            scrolls: true,
        };
    };
    ColumnWidths {
        widths,
        scrolls: false,
    }
}

/// `widths` grown in proportion to them until they add up to `total`, or
/// equally when they are all zero.
fn share_out(widths: &[f32], total: f32) -> Vec<f32> {
    let sum: f32 = widths.iter().sum();
    let spare = total - sum;
    if sum > 0. {
        widths
            .iter()
            .map(|width| width + spare * width / sum)
            .collect()
    } else {
        let count = f32::from(u16::try_from(widths.len()).unwrap_or(u16::MAX).max(1));
        widths.iter().map(|_| total / count).collect()
    }
}

/// Every column at one common width `level`, kept between its `low` and its
/// `high`, the level chosen so the columns add up to `total`. Needs the
/// `low`s to add up to no more than `total` and the `high`s to no less.
fn level(low: &[f32], high: &[f32], total: f32) -> Vec<f32> {
    let at_level = |level: f32| -> Vec<f32> {
        low.iter()
            .zip(high)
            .map(|(low, high)| level.clamp(*low, *high))
            .collect()
    };
    let at = |level: f32| -> f32 { at_level(level).iter().sum() };
    // The sum is piecewise linear in the level, bending only where the level
    // meets a column's low or high, so find the stretch between two bends
    // where it reaches `total` and solve that stretch exactly.
    let mut bends: Vec<f32> = low.iter().chain(high).copied().collect();
    bends.sort_by(f32::total_cmp);
    let mut from = bends.first().copied().unwrap_or(0.);
    if at(from) >= total {
        return at_level(from);
    }
    for &to in &bends {
        let (sum_from, sum_to) = (at(from), at(to));
        // `sum_from` is under `total`, so a stretch that reaches it rises.
        if sum_to >= total {
            return at_level(from + (total - sum_from) * (to - from) / (sum_to - sum_from));
        }
        from = to;
    }
    high.to_vec()
}

#[cfg(test)]
mod tests;
