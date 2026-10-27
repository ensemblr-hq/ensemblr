//! Ensemblr's wordmark, from 0.2's identity (ADR 0128): ENSEMBLR in a
//! five-by-seven dot matrix, its lit cells painted as rounded squares in
//! the theme's ink, so it stays sharp at any scale and in either theme. A
//! few cells dim for a moment and come back, a step every
//! [`STEP_MS`], and only while the wordmark is on screen; under a frozen
//! clock (the snapshots) it holds still.

use std::time::Duration;

use ensemblr_ui::clock::{self, Clock};
use gpui::{
    Context, IntoElement, Render, Styled as _, Task, Window, canvas, fill, point, px, size,
};
use gpui_component::ActiveTheme as _;

/// A letter's seven rows, top first; bit 4 is the leftmost of its five
/// columns.
pub(crate) type Glyph = [u8; 7];

/// The letters, as 0.2's wordmark and app icon draw them.
pub(crate) const E: Glyph = [
    0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
];
const N: Glyph = [
    0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
];
const S: Glyph = [
    0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
];
const M: Glyph = [
    0b10001, 0b11011, 0b10101, 0b10001, 0b10001, 0b10001, 0b10001,
];
const B: Glyph = [
    0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
];
const L: Glyph = [
    0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
];
const R: Glyph = [
    0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
];

/// The word.
const WORD: [Glyph; 8] = [E, N, S, E, M, B, L, R];

/// A letter's columns and rows, and the blank column between letters.
const COLUMNS: usize = 5;
pub(crate) const ROWS: usize = 7;
const GAP: usize = 1;

/// How much of a cell's pitch its square fills, and how round it is.
pub(crate) const FILL: f32 = 0.8;
const ROUND: f32 = 0.16;

/// How long one twinkle step lasts.
const STEP_MS: u64 = 320;

/// About one lit cell in this many is dim in a step.
const DIM_ONE_IN: u64 = 64;

/// How bright a dim cell is.
const DIM: f32 = 0.35;

/// Whether `glyph` lights the cell at `column` (0 is the left) and `row`
/// (0 is the top).
pub(crate) fn lit(glyph: Glyph, column: usize, row: usize) -> bool {
    column < COLUMNS
        && glyph
            .get(row)
            .is_some_and(|bits| bits & (1 << (COLUMNS - 1 - column)) != 0)
}

/// The word's lit cells as (column, row) over its whole width.
fn cells() -> impl Iterator<Item = (usize, usize)> {
    WORD.iter().enumerate().flat_map(|(letter, glyph)| {
        (0..ROWS).flat_map(move |row| {
            (0..COLUMNS)
                .filter(move |&column| lit(*glyph, column, row))
                .map(move |column| (letter * (COLUMNS + GAP) + column, row))
        })
    })
}

/// How many columns the word spans.
const WIDTH: usize = WORD.len() * (COLUMNS + GAP) - GAP;

/// Whether the cell at `column`, `row` is dim in twinkle step `step`: a
/// stable hash, so a step looks the same every time it is drawn.
fn dim(column: usize, row: usize, step: u64) -> bool {
    let cell = (column * ROWS + row) as u64;
    let mut hash =
        cell.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ step.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    hash ^= hash >> 31;
    hash = hash.wrapping_mul(0x94D0_49BB_1331_11EB);
    hash ^= hash >> 29;
    hash.is_multiple_of(DIM_ONE_IN)
}

/// The wordmark's width and height with its cells `pitch` apart.
pub(crate) fn extent(pitch: f32) -> (f32, f32) {
    let trim = pitch * (1. - FILL);
    #[expect(
        clippy::cast_precision_loss,
        reason = "the word is 47 columns by 7 rows"
    )]
    let (columns, rows) = (WIDTH as f32, ROWS as f32);
    (columns * pitch - trim, rows * pitch - trim)
}

/// The wordmark, `pitch` logical pixels from one cell to the next.
pub(crate) struct Wordmark {
    pitch: f32,
    /// The next step, while one is due.
    tick: Option<Task<()>>,
}

impl Wordmark {
    /// A wordmark whose cells sit `pitch` apart.
    pub(crate) const fn new(pitch: f32) -> Self {
        Self { pitch, tick: None }
    }

    /// Asks for the next step's frame, once; a wordmark nobody draws asks
    /// for none after it.
    fn schedule(&mut self, cx: &mut Context<'_, Self>) {
        if self.tick.is_some() || matches!(cx.try_global::<Clock>(), Some(Clock::Frozen(_))) {
            return;
        }
        self.tick = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(STEP_MS))
                .await;
            // The view may be gone: then there is nothing to draw.
            let _ = this.update(cx, |this, cx| {
                this.tick = None;
                cx.notify();
            });
        }));
    }
}

impl Render for Wordmark {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.schedule(cx);
        let step = clock::now_ms(cx) / STEP_MS;
        let ink = cx.theme().foreground;
        let pitch = self.pitch;
        let side = pitch * FILL;
        let (width, height) = extent(pitch);
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                for (column, row) in cells() {
                    let alpha = if dim(column, row, step) { DIM } else { 1. };
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "the word is 47 columns by 7 rows"
                    )]
                    let at = point(px(column as f32 * pitch), px(row as f32 * pitch));
                    window.paint_quad(
                        fill(
                            gpui::Bounds::new(bounds.origin + at, size(px(side), px(side))),
                            ink.opacity(alpha),
                        )
                        .corner_radii(px(side * ROUND)),
                    );
                }
            },
        )
        .w(px(width))
        .h(px(height))
    }
}

#[cfg(test)]
mod tests {
    use super::{E, R, WIDTH, cells, dim, lit};

    #[test]
    fn the_letters_light_the_cells_of_their_dot_matrix() {
        // The E's middle bar stops a cell short of its arms.
        assert!(lit(E, 4, 0) && lit(E, 3, 3) && !lit(E, 4, 3));
        // The R's leg steps down and out.
        assert!(lit(R, 2, 4) && lit(R, 3, 5) && lit(R, 4, 6));
        assert!(!lit(E, 5, 0) && !lit(E, 0, 7), "nothing outside the matrix");
    }

    #[test]
    fn the_word_spans_eight_letters_with_a_blank_column_between() {
        assert_eq!(WIDTH, 47);
        assert!(cells().all(|(column, _)| column < WIDTH && column % 6 != 5));
        assert_eq!(cells().count(), 134);
    }

    #[test]
    fn a_step_dims_a_few_cells_and_the_next_dims_others() {
        let dimmed = |step| {
            cells()
                .filter(|&(c, r)| dim(c, r, step))
                .collect::<Vec<_>>()
        };
        let lit_cells = cells().count();
        let total: usize = (0..200).map(|step| dimmed(step).len()).sum();
        // About one in 64 on average, never most of the word.
        assert!(total > 200 && total < 800, "{total} over 200 steps");
        assert!((0..200).all(|step| dimmed(step).len() < lit_cells / 4));
        assert_ne!(dimmed(1), dimmed(2));
    }
}
