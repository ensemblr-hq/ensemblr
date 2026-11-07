//! The composer's frame both apps draw (Concierge's, ADR 0119): a raised
//! surface a step lighter than the history under it, rounded, on a 1 px
//! edge and a small shadow, with the field and its toolbar inside. The
//! toolbar's groups sit [`GROUP_GAP`] apart, their controls
//! [`CONTROL_GAP`] apart, every control at the default button size.

use gpui::{App, Div, Styled as _};
use gpui_component::{ActiveTheme as _, v_flex};

/// The room between two controls of one toolbar group, in px.
pub const CONTROL_GAP: f32 = crate::space::TIGHT;

/// The room between two toolbar groups, such as what goes in and how it
/// runs, in px.
pub const GROUP_GAP: f32 = crate::space::STACK;

/// The frame: the raised surface, its edge, radius, shadow and padding.
/// The app adds its id, its drop target and its children.
#[must_use]
pub fn frame(cx: &App) -> Div {
    v_flex()
        .rounded_xl()
        .border_1()
        .border_color(cx.theme().input)
        // The raised surface, as the cards that ask above it.
        .bg(cx.theme().popover)
        .shadow_sm()
        .p_2()
        .gap_1()
}
