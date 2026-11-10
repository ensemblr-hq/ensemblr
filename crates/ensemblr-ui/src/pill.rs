//! The status pill both apps draw: 20 px, the small step at the medium
//! weight, on a tint of its tone. The tones come from the theme's hues, so
//! a colour-blind palette and the accent reach every pill.

use gpui::{App, Div, FontWeight, Hsla, ParentElement as _, SharedString, Styled, div, px};
use gpui_component::ActiveTheme as _;

use crate::type_ramp::{SMALL, TypeRamp as _};

/// A pill's height, in px.
pub const HEIGHT: f32 = 20.;

/// What a pill says by colour as well as by its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Grey: running, pending, optional, a source.
    Neutral,
    /// The accent: the user's move.
    Needs,
    /// Failed.
    Failed,
    /// Finished.
    Finished,
    /// A merged pull request: Ensemblr 0.2's purple.
    Merged,
}

/// How strongly a tone's ink tints its fill.
const TINT: f32 = 0.12;

/// A tone's fill and its ink in the current theme.
#[must_use]
pub fn colors(tone: Tone, cx: &App) -> (Hsla, Hsla) {
    let hues = crate::theme::hues(cx);
    let ink = match tone {
        Tone::Neutral => {
            return (
                cx.theme().foreground.opacity(0.06),
                cx.theme().muted_foreground,
            );
        }
        Tone::Needs => hues.attention_text,
        Tone::Failed => hues.failed_text,
        Tone::Finished => hues.finished_text,
        Tone::Merged => hues.merged,
    };
    (ink.opacity(TINT), ink)
}

/// An empty pill in `tone`, for a caller that puts a mark or an icon before
/// its words.
#[must_use]
pub fn frame(tone: Tone, cx: &App) -> Div {
    let (fill, ink) = colors(tone, cx);
    div()
        .flex_none()
        .h(px(HEIGHT))
        .px_2()
        .flex()
        .items_center()
        .gap_1()
        .rounded_full()
        .bg(fill)
        .text_step(SMALL)
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .whitespace_nowrap()
}

/// A pill that says `text` in `tone`.
#[must_use]
pub fn pill(tone: Tone, text: impl Into<SharedString>, cx: &App) -> Div {
    frame(tone, cx).child(text.into())
}
