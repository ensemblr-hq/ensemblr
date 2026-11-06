//! How a multi-line field grows with its text, in both apps: from one line
//! to [`GROW_SHARE`] of the window, then it scrolls inside, and shrinks
//! back as its text goes. The field keeps its caret in view itself.

use gpui::{App, Entity, Window};
use gpui_component::input::TextareaState;

/// How much of the window a field may take before it scrolls inside:
/// about two fifths of its height.
pub const GROW_SHARE: f32 = 0.4;

/// The most lines a field grows to in `room` pixels, with lines
/// `line_height` apart, and never less than one line.
#[must_use]
pub fn grow_rows(room: f32, line_height: f32) -> usize {
    if line_height <= 0. || room.is_nan() {
        return 1;
    }
    let rows = (room / line_height).floor();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a positive, small row count"
    )]
    let rows = rows.max(1.) as usize;
    rows
}

/// The most lines a field grows to in `window`: [`GROW_SHARE`] of its
/// height.
#[must_use]
pub fn window_rows(window: &Window, line_height: f32) -> usize {
    grow_rows(
        f32::from(window.viewport_size().height) * GROW_SHARE,
        line_height,
    )
}

/// A field's cap, kept so the field hears of it only when it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowCap(usize);

impl GrowCap {
    /// The cap the field was built with.
    #[must_use]
    pub const fn new(rows: usize) -> Self {
        Self(rows)
    }

    /// The cap for `window`, for a field built now.
    #[must_use]
    pub fn for_window(window: &Window, line_height: f32) -> Self {
        Self(window_rows(window, line_height))
    }

    /// The most lines the field grows to.
    #[must_use]
    pub const fn rows(self) -> usize {
        self.0
    }

    /// Caps `input` at `rows` lines, when that isn't its cap already.
    pub fn set(&mut self, rows: usize, input: &Entity<TextareaState>, cx: &mut App) {
        if rows != self.0 {
            self.0 = rows;
            input.update(cx, |input, cx| input.set_auto_grow(1, rows, cx));
        }
    }

    /// Caps `input` at [`GROW_SHARE`] of `window`; call it as the view
    /// renders, so a resized window refits the field.
    pub fn fit(
        &mut self,
        input: &Entity<TextareaState>,
        line_height: f32,
        window: &Window,
        cx: &mut App,
    ) {
        self.set(window_rows(window, line_height), input, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_grows_to_two_fifths_of_the_window() {
        assert_eq!(grow_rows(800. * GROW_SHARE, 20.), 16);
        assert_eq!(grow_rows(1000. * GROW_SHARE, 20.), 20);
    }

    #[test]
    fn the_field_always_keeps_one_line() {
        assert_eq!(grow_rows(12., 20.), 1);
        assert_eq!(grow_rows(800., 0.), 1);
        assert_eq!(grow_rows(f32::NAN, 20.), 1);
    }

    #[test]
    fn the_smallest_window_still_grows_past_ten_lines() {
        assert_eq!(grow_rows(600. * GROW_SHARE, 20.), 12);
    }
}
