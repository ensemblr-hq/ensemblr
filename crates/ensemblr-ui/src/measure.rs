//! How wide text draws, before it is laid out.

use gpui::{App, Font, Pixels};

/// The sum of the advances of `text`'s characters in `font` at `size`, in
/// px: its width without shaping's kerning and rounding. `None` where the
/// font lacks a character or can't be read.
#[must_use]
pub fn advance_width(text: &str, font: &Font, size: Pixels, cx: &App) -> Option<f32> {
    let system = cx.text_system();
    let id = system.resolve_font(font);
    text.chars()
        .map(|character| {
            system
                .advance(id, size, character)
                .ok()
                .map(|advance| f32::from(advance.width))
        })
        .sum()
}
