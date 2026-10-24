//! What a client that shows a terminal is sent: the rows that changed since
//! its last frame, as runs of styled text, with the cursor, the selection,
//! the scroll position and the modes (ADR 0114). Colours stay semantic, so
//! the app resolves them against its theme and colour-blind set.
//!
//! A frame with `full` set redraws the whole screen: every row not in
//! `rows` is blank. Without it, only the rows listed change. The daemon
//! keeps a frame's encoded size within a budget, and sends the rows that
//! don't fit in the frames after it, so a client applies frames in order
//! and keeps the rows a frame doesn't list.

use serde::{Deserialize, Serialize};

/// A grid's size in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GridSize {
    /// Columns.
    pub cols: u16,
    /// Rows.
    pub rows: u16,
}

impl GridSize {
    /// The size a terminal starts at, and keeps while nobody shows it.
    pub const DEFAULT: Self = Self { cols: 80, rows: 24 };
    /// The fewest columns or rows.
    pub const MIN: u16 = 2;
    /// The most columns.
    pub const MAX_COLS: u16 = 1000;
    /// The most rows.
    pub const MAX_ROWS: u16 = 500;

    /// The size a client asked for, within [`Self::MIN`] and the maxima.
    #[must_use]
    pub fn clamp(self) -> Self {
        Self {
            cols: self.cols.clamp(Self::MIN, Self::MAX_COLS),
            rows: self.rows.clamp(Self::MIN, Self::MAX_ROWS),
        }
    }
}

/// One cell's size in whole pixels, for the PTY's pixel size and a
/// program's `CSI 14 t`. Zero means unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CellPx {
    /// Its width.
    pub width: u16,
    /// Its height.
    pub height: u16,
}

/// A cell's colour, left for the app to resolve.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TermColor {
    /// The theme's foreground, or background, as the field says.
    #[default]
    Default,
    /// One of the 256 indexed colours: 0 to 15 the theme's, 16 to 231 the
    /// cube, 232 to 255 the greys.
    Ansi(u8),
    /// A colour the program gave exactly.
    Rgb(u8, u8, u8),
}

/// How a cell is underlined.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Underline {
    /// It isn't.
    #[default]
    None,
    /// Once.
    Single,
    /// Twice.
    Double,
    /// With a curl.
    Curly,
    /// Dotted.
    Dotted,
    /// Dashed.
    Dashed,
}

/// A run's look. Inverse is applied already, and hidden text is sent as
/// spaces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a cell's attributes are independent switches, and a field each keeps the wire readable"
)]
pub struct Style {
    /// Its text's colour.
    #[serde(default, skip_serializing_if = "is_default")]
    pub fg: TermColor,
    /// Its cells' colour.
    #[serde(default, skip_serializing_if = "is_default")]
    pub bg: TermColor,
    /// Bold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// Italic.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    /// Faint: the app draws its text at two thirds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dim: bool,
    /// Struck through.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strike: bool,
    /// Underlined.
    #[serde(default, skip_serializing_if = "is_default")]
    pub underline: Underline,
}

/// Cells in a row that look the same, from `col`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Run {
    /// The first cell's column.
    pub col: u16,
    /// The cells' text, combining characters included: one character per
    /// cell, except a wide run's.
    pub text: String,
    /// How it looks.
    #[serde(default, skip_serializing_if = "is_default")]
    pub style: Style,
    /// One wide glyph covering two cells, a run of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wide: bool,
}

/// A link in a row, columns `start` up to `end`: an OSC 8 hyperlink, or an
/// `http(s)://` address in the text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LinkSpan {
    /// Its first column.
    pub start: u16,
    /// The column after its last.
    pub end: u16,
    /// Where it goes.
    pub url: String,
}

/// One row on screen, its trailing blank cells left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Row {
    /// Its line on screen, from 0 at the top.
    pub line: u16,
    /// Its runs, left to right. Cells between two runs are blank.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Run>,
    /// Its links.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkSpan>,
}

/// The cursor's shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorShape {
    /// A block.
    #[default]
    Block,
    /// A line under the cell.
    Underline,
    /// A bar before the cell.
    Beam,
    /// An outlined block: the terminal doesn't have focus.
    HollowBlock,
}

/// Where the cursor is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CursorView {
    /// Its line on screen.
    pub line: u16,
    /// Its column.
    pub col: u16,
    /// Its shape.
    pub shape: CursorShape,
    /// It sits on a wide glyph and covers two cells.
    pub wide: bool,
}

/// The selection, in screen lines. A line can be above the screen
/// (negative) or below it; the app clips it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SelectionView {
    /// Its first cell, as `(line, col)`.
    pub start: (i32, u16),
    /// Its last cell, as `(line, col)`.
    pub end: (i32, u16),
    /// A rectangle rather than a run of text.
    pub block: bool,
}

/// How far the screen is scrolled back into the history.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScrollView {
    /// Lines scrolled back; 0 at the bottom.
    pub offset: u32,
    /// Lines of history above the screen.
    pub history: u32,
}

/// Which mouse events a program asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseReport {
    /// None: the mouse selects.
    #[default]
    Off,
    /// Presses and releases.
    Click,
    /// Those and drags.
    Drag,
    /// Every move.
    Motion,
}

/// How mouse events are written to the program.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseFormat {
    /// X10's bytes, capped at column and line 223.
    #[default]
    X10,
    /// UTF-8 extended coordinates.
    Utf8,
    /// SGR's `CSI < b ; x ; y M`.
    Sgr,
}

/// The modes a program set that change what input means.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each mode is a switch of its own that programs set apart"
)]
pub struct Modes {
    /// The alternate screen is up: a full-screen program runs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alt_screen: bool,
    /// Arrow keys send application sequences (`ESC O A`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub app_cursor: bool,
    /// Pastes are bracketed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bracketed_paste: bool,
    /// The wheel on the alternate screen sends arrow keys.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alternate_scroll: bool,
    /// Focus changes are reported.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focus_in_out: bool,
    /// The mouse events reported.
    #[serde(default, skip_serializing_if = "is_default")]
    pub mouse: MouseReport,
    /// How they are written.
    #[serde(default, skip_serializing_if = "is_default")]
    pub mouse_format: MouseFormat,
}

/// What changed in a terminal since a client's last frame.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Frame {
    /// The grid's size now.
    pub size: GridSize,
    /// Every row not in `rows` is blank: redraw the whole screen.
    pub full: bool,
    /// The rows that changed, top to bottom.
    pub rows: Vec<Row>,
    /// The cursor, unless it is hidden.
    pub cursor: Option<CursorView>,
    /// The selection, if there is one.
    pub selection: Option<SelectionView>,
    /// The scroll position.
    pub scroll: ScrollView,
    /// The modes.
    pub modes: Modes,
}

/// The colours a client draws a terminal in, for the daemon's answers to a
/// program that asks for them (OSC 4, 10, 11 and 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Palette {
    /// The theme is dark.
    pub dark: bool,
    /// The default foreground.
    pub fg: [u8; 3],
    /// The default background.
    pub bg: [u8; 3],
    /// The cursor.
    pub cursor: [u8; 3],
    /// Colours 0 to 15.
    pub ansi: [[u8; 3]; 16],
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

#[cfg(test)]
mod tests {
    use super::{GridSize, Row, Run, Style, TermColor};

    #[test]
    fn a_size_out_of_range_is_brought_into_it() {
        let asked = GridSize {
            cols: 0,
            rows: 9000,
        };

        assert_eq!(
            asked.clamp(),
            GridSize {
                cols: GridSize::MIN,
                rows: GridSize::MAX_ROWS
            }
        );
    }

    #[test]
    fn a_plain_run_is_written_with_its_text_alone() {
        let row = Row {
            line: 3,
            runs: vec![Run {
                col: 0,
                text: "ok".into(),
                ..Run::default()
            }],
            links: Vec::new(),
        };
        let red = Style {
            fg: TermColor::Ansi(1),
            bold: true,
            ..Style::default()
        };

        assert_eq!(
            serde_json::to_string(&row).unwrap(),
            r#"{"line":3,"runs":[{"col":0,"text":"ok"}]}"#
        );
        assert_eq!(
            serde_json::to_string(&red).unwrap(),
            r#"{"fg":{"ansi":1},"bold":true}"#
        );
    }
}
