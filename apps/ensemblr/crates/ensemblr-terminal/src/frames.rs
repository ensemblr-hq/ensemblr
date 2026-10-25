//! Frames for the clients that show a terminal: each watcher's pending
//! rows, folded from the grid's damage only when a watcher asks, and the
//! rows encoded as styled runs with their links. A terminal nobody watches
//! never gets here.

use std::mem;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermDamage;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::COUNT;
use alacritty_terminal::vte::ansi::{Color, CursorShape as GridCursor, NamedColor};
use ensemblr_core::terminal::{
    CursorShape, CursorView, Frame, GridSize, LinkSpan, Modes, Row, Run, ScrollView, SelectionView,
    Style, TermColor, Underline, links,
};

use crate::emulator::{Emulator, FALLBACK};
use crate::{FRAME_BUDGET, OnDirty};

/// What a row costs in a frame beyond its text, roughly as JSON.
const ROW_COST: usize = 24;
/// What a run or a link costs beyond its text.
const RUN_COST: usize = 48;

/// One watcher: what it hasn't been sent, and what it saw last.
pub(crate) struct Slot {
    pub(crate) id: u64,
    pending: Pending,
    on_dirty: OnDirty,
    seen: Option<Seen>,
}

impl Slot {
    /// Tells the watcher to ask for a frame.
    pub(crate) fn dirty(&self) {
        (self.on_dirty)();
    }
}

/// The rows a watcher is owed.
#[derive(Default)]
enum Pending {
    #[default]
    Clean,
    Lines(Lines),
    Full,
}

impl Pending {
    fn insert(&mut self, line: usize) {
        match self {
            Self::Clean => {
                let mut lines = Lines::default();
                lines.insert(line);
                *self = Self::Lines(lines);
            }
            Self::Lines(lines) => lines.insert(line),
            Self::Full => {}
        }
    }
}

/// A set of screen lines, at most [`GridSize::MAX_ROWS`].
#[derive(Clone, Copy, Default)]
struct Lines([u64; 8]);

impl Lines {
    fn insert(&mut self, line: usize) {
        if let Some(word) = self.0.get_mut(line / 64) {
            *word |= 1 << (line % 64);
        }
    }

    fn contains(self, line: usize) -> bool {
        self.0
            .get(line / 64)
            .is_some_and(|word| word & (1 << (line % 64)) != 0)
    }
}

/// Everything in a frame but its rows.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Seen {
    size: GridSize,
    cursor: Option<CursorView>,
    selection: Option<SelectionView>,
    scroll: ScrollView,
    modes: Modes,
}

impl Emulator {
    /// A new watcher, owed a full frame. The damage so far goes to the
    /// others first, so the next fold holds only what comes after.
    pub(crate) fn watch(&mut self, on_dirty: OnDirty) -> u64 {
        self.fold_damage();
        let id = self.next_slot;
        self.next_slot += 1;
        self.slots.push(Slot {
            id,
            pending: Pending::Full,
            on_dirty,
            seen: None,
        });
        id
    }

    /// Forgets watcher `id`.
    pub(crate) fn unwatch(&mut self, id: u64) {
        self.slots.retain(|slot| slot.id != id);
    }

    /// Watcher `id` lost a frame: its next one is full.
    pub(crate) fn resync(&mut self, id: u64) {
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.id == id) {
            slot.pending = Pending::Full;
            slot.seen = None;
            slot.dirty();
        }
    }

    /// Every watcher's next frame is full: the colours changed.
    pub(crate) fn redraw(&mut self) {
        for slot in &mut self.slots {
            slot.pending = Pending::Full;
        }
        self.dirty();
    }

    /// What watcher `id` hasn't been sent, within [`FRAME_BUDGET`]; `None`
    /// when nothing changed for it.
    pub(crate) fn take_frame(&mut self, id: u64) -> Option<Frame> {
        if self.touched {
            self.fold_damage();
        }
        let seen = self.seen();
        let index = self.slots.iter().position(|slot| slot.id == id)?;
        let slot = self.slots.get_mut(index)?;
        let pending = mem::take(&mut slot.pending);
        if matches!(pending, Pending::Clean) && slot.seen == Some(seen) {
            return None;
        }
        let full = matches!(pending, Pending::Full);
        let (rows, later) = self.rows(&pending);
        let slot = self.slots.get_mut(index)?;
        slot.seen = Some(seen);
        if let Some(later) = later {
            slot.pending = Pending::Lines(later);
            slot.dirty();
        }
        Some(Frame {
            size: seen.size,
            full,
            rows,
            cursor: seen.cursor,
            selection: seen.selection,
            scroll: seen.scroll,
            modes: seen.modes,
        })
    }

    /// The rows `pending` names, encoded, as many as [`FRAME_BUDGET`] holds,
    /// and the ones left over. A full frame leaves out blank rows: it says
    /// they are blank.
    fn rows(&self, pending: &Pending) -> (Vec<Row>, Option<Lines>) {
        let full = matches!(pending, Pending::Full);
        let wanted = (0..usize::from(self.size.rows)).filter(|&line| match pending {
            Pending::Clean => false,
            Pending::Lines(lines) => lines.contains(line),
            Pending::Full => true,
        });
        let (mut rows, mut later, mut bytes) = (Vec::new(), None::<Lines>, 0);
        for line in wanted {
            if let Some(later) = &mut later {
                later.insert(line);
                continue;
            }
            let row = self.encode_row(line);
            if full && row.runs.is_empty() && row.links.is_empty() {
                continue;
            }
            bytes += cost(&row);
            if bytes > FRAME_BUDGET && !rows.is_empty() {
                let mut left = Lines::default();
                left.insert(line);
                later = Some(left);
                continue;
            }
            rows.push(row);
        }
        (rows, later)
    }

    /// Adds the grid's damage since the last fold to every watcher's
    /// pending rows, and clears it.
    fn fold_damage(&mut self) {
        #[cfg(test)]
        {
            self.damage_reads += 1;
        }
        self.touched = false;
        let Self { term, slots, .. } = self;
        match term.damage() {
            TermDamage::Full => slots
                .iter_mut()
                .for_each(|slot| slot.pending = Pending::Full),
            TermDamage::Partial(lines) => {
                for damaged in lines {
                    for slot in slots.iter_mut() {
                        slot.pending.insert(damaged.line);
                    }
                }
            }
        }
        term.reset_damage();
    }

    fn seen(&self) -> Seen {
        let content = self.term.renderable_content();
        let offset = i32::try_from(content.display_offset).unwrap_or(i32::MAX);
        let rows = i32::from(self.size.rows);
        let at = content.cursor.point;
        let line = at.line.0.saturating_add(offset);
        let shape = match content.cursor.shape {
            _ if !self.term.is_focused => Some(CursorShape::HollowBlock),
            GridCursor::Block => Some(CursorShape::Block),
            GridCursor::Underline => Some(CursorShape::Underline),
            GridCursor::Beam => Some(CursorShape::Beam),
            GridCursor::HollowBlock => Some(CursorShape::HollowBlock),
            GridCursor::Hidden => None,
        };
        let cursor = shape
            .filter(|_| content.cursor.shape != GridCursor::Hidden && (0..rows).contains(&line))
            .map(|shape| CursorView {
                line: to_u16(line),
                col: to_u16(at.column.0),
                shape,
                wide: self.term.grid()[at].flags.contains(Flags::WIDE_CHAR),
            });
        let selection = content.selection.map(|range| SelectionView {
            start: (
                range.start.line.0.saturating_add(offset),
                to_u16(range.start.column.0),
            ),
            end: (
                range.end.line.0.saturating_add(offset),
                to_u16(range.end.column.0),
            ),
            block: range.is_block,
        });
        Seen {
            size: self.size,
            cursor,
            selection,
            scroll: ScrollView {
                offset: to_u32(content.display_offset),
                history: to_u32(self.term.grid().history_size()),
            },
            modes: self.modes(),
        }
    }

    /// Screen line `line` as runs, its trailing blanks left out.
    fn encode_row(&self, line: usize) -> Row {
        let grid = self.term.grid();
        let offset = i32::try_from(grid.display_offset()).unwrap_or(i32::MAX);
        let row = &grid[Line(i32::try_from(line).unwrap_or(i32::MAX) - offset)];
        let cells = (0..grid.columns()).map(|column| &row[Column(column)]);
        let end = cells
            .clone()
            .rposition(|cell| !is_blank(cell))
            .map_or(0, |last| last + 1);
        let mut builder = RowBuilder::default();
        for (column, cell) in cells.take(end).enumerate() {
            if !cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                builder.push(to_u16(column), cell, self.style_of(cell));
            }
        }
        builder.finish(to_u16(line))
    }

    /// How `cell` looks, inverse applied.
    fn style_of(&self, cell: &Cell) -> Style {
        let flags = cell.flags;
        let (mut fg, mut bg) = (self.color(cell.fg), self.color(cell.bg));
        if flags.contains(Flags::INVERSE) {
            let palette = self.palette.unwrap_or(FALLBACK);
            let front = if bg == TermColor::Default {
                rgb(palette.bg)
            } else {
                bg
            };
            let back = if fg == TermColor::Default {
                rgb(palette.fg)
            } else {
                fg
            };
            (fg, bg) = (front, back);
        }
        let underline = if flags.contains(Flags::DOUBLE_UNDERLINE) {
            Underline::Double
        } else if flags.contains(Flags::UNDERCURL) {
            Underline::Curly
        } else if flags.contains(Flags::DOTTED_UNDERLINE) {
            Underline::Dotted
        } else if flags.contains(Flags::DASHED_UNDERLINE) {
            Underline::Dashed
        } else if flags.contains(Flags::UNDERLINE) {
            Underline::Single
        } else {
            Underline::None
        };
        Style {
            fg,
            bg,
            bold: flags.contains(Flags::BOLD),
            italic: flags.contains(Flags::ITALIC),
            dim: flags.contains(Flags::DIM),
            strike: flags.contains(Flags::STRIKEOUT),
            underline,
        }
    }

    /// `color` as the app resolves it against its theme; one the program
    /// set with OSC 4, 10 or 11 is sent as itself.
    fn color(&self, color: Color) -> TermColor {
        let (index, otherwise) = match color {
            Color::Spec(spec) => return TermColor::Rgb(spec.r, spec.g, spec.b),
            Color::Indexed(index) => (usize::from(index), TermColor::Ansi(index)),
            Color::Named(named) => {
                let index = named as usize;
                let dim = NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize;
                if dim.contains(&index) {
                    let ansi = index - NamedColor::DimBlack as usize;
                    return TermColor::Ansi(u8::try_from(ansi).unwrap_or_default());
                }
                let ansi = u8::try_from(index).ok().filter(|ansi| *ansi < 16);
                (index, ansi.map_or(TermColor::Default, TermColor::Ansi))
            }
        };
        match (index < COUNT).then(|| self.term.colors()[index]).flatten() {
            Some(own) => TermColor::Rgb(own.r, own.g, own.b),
            None => otherwise,
        }
    }
}

/// A row's runs and links as its cells are walked left to right.
#[derive(Default)]
struct RowBuilder {
    runs: Vec<Run>,
    links: Vec<LinkSpan>,
    /// The row's text, and where each cell's text starts in it.
    text: String,
    starts: Vec<(usize, u16, u16)>,
}

impl RowBuilder {
    fn push(&mut self, column: u16, cell: &Cell, style: Style) {
        let wide = cell.flags.contains(Flags::WIDE_CHAR);
        let width = if wide { 2 } else { 1 };
        let joins = self
            .runs
            .last()
            .is_some_and(|run| !run.wide && !wide && run.style == style);
        if !joins {
            self.runs.push(Run {
                col: column,
                text: String::new(),
                style,
                wide,
            });
        }
        let start = self.text.len();
        if cell.flags.contains(Flags::HIDDEN) {
            self.text.push(' ');
        } else {
            self.text.push(cell.c);
            self.text.extend(cell.zerowidth().unwrap_or_default());
        }
        self.starts.push((start, column, width));
        if let Some(run) = self.runs.last_mut() {
            run.text
                .push_str(self.text.get(start..).unwrap_or_default());
        }
        if let Some(link) = cell.hyperlink() {
            match self.links.last_mut() {
                Some(open) if open.end == column && open.url == link.uri() => {
                    open.end = column + width;
                }
                _ => self.links.push(LinkSpan {
                    start: column,
                    end: column + width,
                    url: link.uri().to_owned(),
                }),
            }
        }
    }

    fn finish(mut self, line: u16) -> Row {
        if self.text.contains("://") {
            for range in links::detect(&self.text) {
                let Some(start) = self.starts.iter().find(|(at, ..)| *at >= range.start) else {
                    continue;
                };
                let end = self
                    .starts
                    .iter()
                    .take_while(|(at, ..)| *at < range.end)
                    .last()
                    .map_or(start.1, |(_, column, width)| column + width);
                let Some(url) = self.text.get(range) else {
                    continue;
                };
                self.links.push(LinkSpan {
                    start: start.1,
                    end,
                    url: url.to_owned(),
                });
            }
        }
        Row {
            line,
            runs: self.runs,
            links: self.links,
        }
    }
}

/// Whether `cell` draws nothing: a space on the default background, with
/// no underline, strike or inverse, or a wide glyph's spacer.
fn is_blank(cell: &Cell) -> bool {
    if cell
        .flags
        .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
    {
        return true;
    }
    (cell.c == ' ' || cell.flags.contains(Flags::HIDDEN))
        && cell.zerowidth().is_none_or(<[char]>::is_empty)
        && !cell
            .flags
            .intersects(Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT)
        && cell.bg == Color::Named(NamedColor::Background)
}

/// What `row` adds to a frame, roughly.
fn cost(row: &Row) -> usize {
    let runs: usize = row.runs.iter().map(|run| run.text.len() + RUN_COST).sum();
    let links: usize = row.links.iter().map(|link| link.url.len() + RUN_COST).sum();
    ROW_COST + runs + links
}

const fn rgb([r, g, b]: [u8; 3]) -> TermColor {
    TermColor::Rgb(r, g, b)
}

fn to_u16(value: impl TryInto<u16>) -> u16 {
    value.try_into().unwrap_or(u16::MAX)
}

fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}
