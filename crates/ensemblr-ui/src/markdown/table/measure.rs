//! What a table's columns need, measured with the text style the table is
//! drawn in.

use gpui::{App, FontStyle, FontWeight, Pixels, SharedString, TextRun, TextStyle, Window};
use gpui_component::ActiveTheme as _;

use super::{CELL_PADDING_X, DIVIDER};
use crate::model::table::{ColumnNeeds, Look, Table, words};

/// The table's needs and what they were measured for, so a frame that draws
/// the same table in the same style measures nothing.
pub(super) struct Measured {
    markdown: String,
    style: TextStyle,
    rem_size: Pixels,
    pub(super) needs: Vec<ColumnNeeds>,
}

impl Measured {
    /// Whether these are the needs of `table` in `style`.
    pub(super) fn holds(&self, table: &Table, style: &TextStyle, rem_size: Pixels) -> bool {
        self.markdown == table.markdown && &self.style == style && self.rem_size == rem_size
    }
}

/// What each of `table`'s columns needs, its cells' padding and divider in.
pub(super) fn measure(table: &Table, window: &Window, cx: &App) -> Measured {
    let style = window.text_style();
    let rem_size = window.rem_size();
    let shaper = Shaper {
        font_size: style.font_size.to_pixels(rem_size),
        mono: cx.theme().mono_font_family.clone(),
        style: &style,
        window,
    };
    // A line wraps after the space that follows a word, so a column as wide
    // as its longest word and no wider starts the next line with that space.
    let space = shaper.width(" ", Look::default());
    let columns = table.columns();
    let mut needs = vec![ColumnNeeds::default(); columns];
    for row in &table.rows {
        for (index, cell) in row.iter().enumerate() {
            let around = CELL_PADDING_X * 2. + if index + 1 < columns { DIVIDER } else { 0. };
            // Its widest line, a line break in it starting the next.
            let (mut cell_width, mut line) = (0_f32, 0_f32);
            for run in &cell.runs {
                for (part, text) in run.text.split('\n').enumerate() {
                    if part > 0 {
                        cell_width = cell_width.max(line);
                        line = 0.;
                    }
                    line += shaper.width(text, run.look);
                }
            }
            let cell_width = cell_width.max(line);
            let word = words(&cell.runs)
                .iter()
                .map(|word| {
                    word.iter()
                        .map(|piece| shaper.width(&piece.text, piece.look))
                        .sum::<f32>()
                })
                .fold(0., f32::max);
            if let Some(column) = needs.get_mut(index) {
                column.word = column.word.max((word + space).ceil() + around);
                column.cell = column.cell.max(cell_width.ceil() + around);
            }
        }
    }
    Measured {
        markdown: table.markdown.clone(),
        style: style.clone(),
        rem_size,
        needs,
    }
}

/// Shapes text the way a cell draws it.
struct Shaper<'a> {
    font_size: Pixels,
    mono: SharedString,
    style: &'a TextStyle,
    window: &'a Window,
}

impl Shaper<'_> {
    /// How wide `text` in `look` is on one line, in pixels.
    fn width(&self, text: &str, look: Look) -> f32 {
        if text.is_empty() {
            return 0.;
        }
        let mut font = self.style.font();
        if look.strong {
            font.weight = FontWeight::BOLD;
        }
        if look.emphasis {
            font.style = FontStyle::Italic;
        }
        if look.code {
            font.family = self.mono.clone();
        }
        let runs = [TextRun {
            len: text.len(),
            font,
            color: self.style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }];
        f32::from(
            self.window
                .text_system()
                .layout_line(text, self.font_size, &runs, None)
                .width,
        )
    }
}
