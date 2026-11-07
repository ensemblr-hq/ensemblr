//! The split button both apps draw: an action, and beside it the chevron
//! that opens its menu, joined as one control. Run a script, Open in.
//!
//! Both halves take the dense size here, whatever size the caller gave
//! either, so they share one height and one baseline: a label with a key
//! chord beside an icon-only chevron would otherwise come out at 24 px
//! beside 28 px, since gpui-component sizes a labelled small button and an
//! icon-only dense one differently.

use gpui::{Div, ParentElement as _, Styled as _};
use gpui_component::button::Button;
use gpui_component::h_flex;

use crate::parts::Dense as _;

/// `main` and `more` as one split button: `main` loses its right corners,
/// `more` its left ones and its left edge, so the seam is one line. Put a
/// half's own handlers, probes and tooltips on its button before passing
/// it; nothing here wraps either.
#[must_use]
pub fn split_button(main: Button, more: Button) -> Div {
    h_flex()
        .flex_none()
        .child(main.dense().rounded_r_none())
        .child(more.dense().rounded_l_none().border_l_0())
}

/// [`split_button`] at [`crate::nested::BAR_CONTROL`], for a bar of tabs
/// such as the dock's: both halves at the small step, which is that tall
/// with a label and without one, so they keep one height and baseline. A
/// key chord crowds a half this short: put it in the half's tooltip.
#[must_use]
pub fn compact(main: Button, more: Button) -> Div {
    use crate::nested::InBar as _;
    h_flex()
        .flex_none()
        .child(main.in_bar().rounded_r_none())
        .child(more.in_bar().rounded_l_none().border_l_0())
}

#[cfg(test)]
mod tests;
