//! The grid as text: the whole history and screen as ANSI for the saved
//! scrollback, which reflows when fed to a grid of another width, and the
//! last lines, plain or with SGR, for the CLI's snapshot and phase 12's
//! `read_terminal_output`.

use std::fmt::Write as _;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use crate::emulator::Emulator;

/// The attributes the serializer writes; the rest is the grid's own.
const STYLED: Flags = Flags::BOLD
    .union(Flags::ITALIC)
    .union(Flags::DIM)
    .union(Flags::ALL_UNDERLINES)
    .union(Flags::INVERSE)
    .union(Flags::HIDDEN)
    .union(Flags::STRIKEOUT);

impl Emulator {
    /// The primary screen and its history as ANSI text, oldest line first,
    /// cut to the newest whole lines that fit in `max_bytes`. A program on
    /// the alternate screen is taken off it first: the terminal is saved
    /// only as it stops.
    pub(crate) fn history_ansi(&mut self, max_bytes: usize) -> Vec<u8> {
        if self.modes().alt_screen {
            self.term.swap_alt();
        }
        let grid = self.term.grid();
        let (top, bottom) = (grid.topmost_line().0, grid.bottommost_line().0);
        newest_lines(self.lines(top, bottom, true).into_bytes(), max_bytes)
    }

    /// The last `max_lines` lines with something in them, as plain text
    /// or, with `ansi`, with SGR.
    pub(crate) fn text(&self, ansi: bool, max_lines: usize) -> String {
        let grid = self.term.grid();
        let top = grid.topmost_line().0;
        let Some(bottom) = (top..=grid.bottommost_line().0)
            .rev()
            .find(|&line| end_of(&grid[Line(line)], grid.columns()) > 0)
        else {
            return String::new();
        };
        let count = i32::try_from(max_lines).unwrap_or(i32::MAX).max(1);
        let from = bottom.saturating_sub(count - 1).max(top);
        self.lines(from, bottom, ansi)
    }

    /// Lines `from` to `to` of the grid, trailing blank lines left out.
    fn lines(&self, from: i32, to: i32, ansi: bool) -> String {
        let grid = self.term.grid();
        let columns = grid.columns();
        let last = (from..=to)
            .rev()
            .find(|&line| end_of(&grid[Line(line)], columns) > 0);
        let mut out = Writer {
            out: String::new(),
            ansi,
            style: DEFAULT,
        };
        let Some(last) = last else {
            return out.out;
        };
        for line in from..=last {
            let row = &grid[Line(line)];
            let wrapped = row[Column(columns - 1)].flags.contains(Flags::WRAPLINE);
            let end = if wrapped {
                columns
            } else {
                end_of(row, columns)
            };
            for column in 0..end {
                out.cell(&row[Column(column)]);
            }
            if !wrapped {
                out.newline();
            }
        }
        out.reset();
        out.out
    }
}

/// The end of `text` that fits in `max_bytes`, from the start of a line:
/// each line of [`Emulator::lines`] ends in CR LF with its style reset, and
/// no cell holds either, so what is kept starts clean.
fn newest_lines(mut text: Vec<u8>, max_bytes: usize) -> Vec<u8> {
    let Some(over) = text.len().checked_sub(max_bytes).filter(|&over| over > 0) else {
        return text;
    };
    let from = over.saturating_sub(2);
    let start = text[from..]
        .windows(2)
        .position(|pair| pair == b"\r\n")
        .map_or(text.len(), |at| from + at + 2);
    text.drain(..start);
    text
}

/// The column after `row`'s last cell with something in it.
fn end_of(row: &alacritty_terminal::grid::Row<Cell>, columns: usize) -> usize {
    (0..columns)
        .rposition(|column| {
            let cell = &row[Column(column)];
            cell.c != ' '
                || cell.bg != Color::Named(NamedColor::Background)
                || cell
                    .flags
                    .intersects(Flags::INVERSE | Flags::ALL_UNDERLINES)
        })
        .map_or(0, |last| last + 1)
}

/// Text being written, and the style it is in.
struct Writer {
    out: String,
    ansi: bool,
    style: (Color, Color, Flags),
}

impl Writer {
    fn cell(&mut self, cell: &Cell) {
        if cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            return;
        }
        if self.ansi {
            let style = (cell.fg, cell.bg, cell.flags & STYLED);
            if self.style != style {
                self.style = style;
                sgr(&mut self.out, style);
            }
        }
        self.out.push(cell.c);
        self.out.extend(cell.zerowidth().unwrap_or_default());
    }

    /// Ends a row that didn't wrap. The style ends with it, so a scroll
    /// paints no colour into the next row.
    fn newline(&mut self) {
        self.reset();
        self.out.push_str(if self.ansi { "\r\n" } else { "\n" });
    }

    fn reset(&mut self) {
        if self.ansi && self.style != DEFAULT {
            self.style = DEFAULT;
            self.out.push_str("\x1b[0m");
        }
    }
}

const DEFAULT: (Color, Color, Flags) = (
    Color::Named(NamedColor::Foreground),
    Color::Named(NamedColor::Background),
    Flags::empty(),
);

/// Writes the SGR that sets `style` from scratch.
fn sgr(out: &mut String, (fg, bg, flags): (Color, Color, Flags)) {
    out.push_str("\x1b[0");
    let attributes = [
        (Flags::BOLD, "1"),
        (Flags::DIM, "2"),
        (Flags::ITALIC, "3"),
        (Flags::UNDERLINE, "4"),
        (Flags::DOUBLE_UNDERLINE, "4:2"),
        (Flags::UNDERCURL, "4:3"),
        (Flags::DOTTED_UNDERLINE, "4:4"),
        (Flags::DASHED_UNDERLINE, "4:5"),
        (Flags::INVERSE, "7"),
        (Flags::HIDDEN, "8"),
        (Flags::STRIKEOUT, "9"),
    ];
    for (flag, code) in attributes {
        if flags.contains(flag) {
            out.push(';');
            out.push_str(code);
        }
    }
    color(out, fg, 30);
    color(out, bg, 40);
    out.push('m');
}

/// Writes `color` as a foreground (`base` 30) or background (40).
fn color(out: &mut String, color: Color, base: u8) {
    let named = |index: usize| {
        let index = u8::try_from(index).unwrap_or_default();
        if index < 8 {
            base + index
        } else {
            base + 60 + index - 8
        }
    };
    let _infallible = match color {
        Color::Named(name) if (name as usize) < 16 => write!(out, ";{}", named(name as usize)),
        Color::Named(name)
            if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize)
                .contains(&(name as usize)) =>
        {
            write!(
                out,
                ";{}",
                named(name as usize - NamedColor::DimBlack as usize)
            )
        }
        Color::Named(_) => Ok(()),
        Color::Indexed(index) => write!(out, ";{};5;{index}", base + 8),
        Color::Spec(rgb) => write!(out, ";{};2;{};{};{}", base + 8, rgb.r, rgb.g, rgb.b),
    };
}
