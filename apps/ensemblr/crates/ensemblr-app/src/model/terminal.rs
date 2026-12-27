//! A terminal's screen as plain data (phase 9, Builder C): the rows the
//! daemon's frames left, each kept as shaped-once strings until a frame
//! changes it, the cursor, the selection, the scroll position and the
//! modes; the grid size bounds and a cell make; the cell under a point;
//! a GPUI keystroke as a key and modifiers; and which chords are the
//! app's. A hidden terminal has none of it.

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod fixtures;
mod keys;

use ensemblr_core::terminal::{
    CursorView, Frame, GridSize, LinkSpan, Modes, Row, ScrollView, SelectionView, Side, Style,
};
use gpui::SharedString;
use unicode_width::UnicodeWidthChar as _;

pub(crate) use keys::{is_app_chord, is_printable, key_from_gpui};

/// Cells of one row that look the same, their text shared so GPUI's line
/// layout cache finds it again while the row doesn't change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cells {
    /// The first cell's column.
    pub(crate) col: u16,
    /// How many cells it covers.
    pub(crate) width: u16,
    /// Its text.
    pub(crate) text: SharedString,
    /// How it looks.
    pub(crate) style: Style,
    /// One glyph two cells wide.
    pub(crate) wide: bool,
}

/// One row on screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Line {
    /// Its runs, left to right.
    pub(crate) runs: Vec<Cells>,
    /// Its links.
    pub(crate) links: Vec<LinkSpan>,
}

impl Line {
    fn of(row: Row) -> Self {
        Self {
            runs: row
                .runs
                .into_iter()
                .map(|run| Cells {
                    col: run.col,
                    width: if run.wide { 2 } else { cells(&run.text) },
                    text: run.text.into(),
                    style: run.style,
                    wide: run.wide,
                })
                .collect(),
            links: row.links,
        }
    }

    /// Its text, blanks between runs filled in.
    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        let mut at = 0;
        for run in &self.runs {
            text.extend(std::iter::repeat_n(
                ' ',
                usize::from(run.col.saturating_sub(at)),
            ));
            text.push_str(&run.text);
            at = run.col + run.width;
        }
        text
    }
}

/// How many cells `text`, a narrow run's, covers: one a character, but those
/// that join the one before (combining marks, joiners, variation selectors).
fn cells(text: &str) -> u16 {
    let count = text.chars().filter(|c| !joins(*c)).count();
    u16::try_from(count).unwrap_or(u16::MAX)
}

/// Returns the glyph `cell` cells into `text`, a narrow run's: its character
/// with the marks that draw on it; `None` past the run's end.
pub(crate) fn glyph_at(text: &str, cell: usize) -> Option<&str> {
    let mut starts = text
        .char_indices()
        .filter(|(_, c)| !joins(*c))
        .map(|(at, _)| at)
        .skip(cell);
    let start = starts.next()?;
    text.get(start..starts.next().unwrap_or(text.len()))
}

/// Whether `c` draws on the character before it rather than in a cell of
/// its own: one of no width, by the table the daemon's grid places it with.
fn joins(c: char) -> bool {
    c.width() == Some(0)
}

/// A terminal's screen, as its frames left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Screen {
    size: GridSize,
    lines: Vec<Line>,
    cursor: Option<CursorView>,
    selection: Option<SelectionView>,
    scroll: ScrollView,
    modes: Modes,
}

impl Screen {
    /// The screen a subscription's first frame, a full one, shows.
    pub(crate) fn new(frame: Frame) -> Self {
        let mut screen = Self {
            size: frame.size,
            lines: Vec::new(),
            cursor: None,
            selection: None,
            scroll: ScrollView::default(),
            modes: Modes::default(),
        };
        screen.apply(frame);
        screen
    }

    /// Applies the next frame: with `full`, every row it doesn't list is
    /// blank; otherwise a row it doesn't list keeps what it showed. Rows
    /// below a smaller size go.
    pub(crate) fn apply(&mut self, frame: Frame) {
        if frame.full {
            self.lines.clear();
        }
        self.lines
            .resize(usize::from(frame.size.rows), Line::default());
        for row in frame.rows {
            if let Some(line) = self.lines.get_mut(usize::from(row.line)) {
                *line = Line::of(row);
            }
        }
        self.size = frame.size;
        self.cursor = frame.cursor;
        self.selection = frame.selection;
        self.scroll = frame.scroll;
        self.modes = frame.modes;
    }

    /// The grid's size.
    pub(crate) const fn size(&self) -> GridSize {
        self.size
    }

    /// Every row on screen, top to bottom.
    pub(crate) fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The cursor, unless it is hidden.
    pub(crate) const fn cursor(&self) -> Option<CursorView> {
        self.cursor
    }

    /// The modes the program set.
    pub(crate) const fn modes(&self) -> Modes {
        self.modes
    }

    /// Whether anything is selected, on screen or scrolled off it.
    pub(crate) const fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    /// The selection's part on screen, a span per line: `(line, first
    /// column, the column after the last)`, clipped to the grid.
    pub(crate) fn selection_spans(&self) -> Vec<(u16, u16, u16)> {
        let Some(selection) = self.selection else {
            return Vec::new();
        };
        let (mut from, mut to) = (selection.start, selection.end);
        if to < from {
            std::mem::swap(&mut from, &mut to);
        }
        let cols = self.size.cols;
        let last = i32::from(self.size.rows) - 1;
        (from.0.max(0)..=to.0.min(last))
            .filter_map(|line| {
                let (start, end) = if selection.block {
                    (from.1.min(to.1), from.1.max(to.1).saturating_add(1))
                } else {
                    let start = if line == from.0 { from.1 } else { 0 };
                    let end = if line == to.0 {
                        to.1.saturating_add(1)
                    } else {
                        cols
                    };
                    (start, end)
                };
                let end = end.min(cols);
                let line = u16::try_from(line).ok()?;
                (start < end).then_some((line, start, end))
            })
            .collect()
    }

    /// The link at a cell, if any.
    pub(crate) fn link_at(&self, line: u16, col: u16) -> Option<&LinkSpan> {
        self.lines
            .get(usize::from(line))?
            .links
            .iter()
            .find(|link| (link.start..link.end).contains(&col))
    }
}

/// The grid a box `width` by `height` holds in cells `cell_width` by
/// `cell_height`, within the sizes the daemon takes.
pub(crate) fn grid_size(width: f32, height: f32, cell_width: f32, cell_height: f32) -> GridSize {
    let count = |length: f32, cell: f32| {
        if cell > 0. && length.is_finite() {
            whole((length / cell).floor())
        } else {
            0
        }
    };
    GridSize {
        cols: count(width, cell_width),
        rows: count(height, cell_height),
    }
    .clamp()
}

/// The cell at `x`, `y` from the grid's top left, in a grid `size` of
/// cells `cell_width` by `cell_height`: its line, its column and which
/// half of it.
pub(crate) fn cell_at(
    x: f32,
    y: f32,
    cell_width: f32,
    cell_height: f32,
    size: GridSize,
) -> (u16, u16, Side) {
    let across = (x / cell_width).max(0.);
    let col = whole(across.floor()).min(size.cols.saturating_sub(1));
    let line = whole((y / cell_height).max(0.).floor()).min(size.rows.saturating_sub(1));
    let half = if across.fract() < 0.5 {
        Side::Left
    } else {
        Side::Right
    };
    (line, col, half)
}

/// `value`, a whole non-negative number, as a `u16`, saturating.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a float cast saturates, which is what a cell count wants"
)]
const fn whole(value: f32) -> u16 {
    value as u16
}

#[cfg(test)]
mod tests;
