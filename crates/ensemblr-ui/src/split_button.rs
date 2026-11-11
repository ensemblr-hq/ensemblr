//! The split button both apps draw: an action, and beside it the chevron
//! that opens its menu, joined as one control. Run a script, Open in.
//!
//! Both halves take the dense size's icon and label here, whatever size
//! the caller gave either, at the height the caller asks, so they share one
//! height and one baseline: a label with a key chord beside an icon-only
//! chevron would otherwise come out at 24 px beside 28 px, since
//! gpui-component sizes a labelled small button and an icon-only dense one
//! differently.

use gpui::{Div, ElementId, ParentElement as _, Stateful, Styled as _, px};
use gpui_component::button::Button;
use gpui_component::h_flex;

use crate::parts::Dense as _;

/// `main` and `more` as one split button `height` px tall
/// ([`crate::parts::DENSE_CONTROL`] in a row, the title band's buttons'
/// height beside them): `main` loses its right corners, `more` its left
/// ones and its left edge, so the seam is one line. Put a half's own
/// handlers, probes and tooltips on its button before passing it; nothing
/// here wraps either.
#[must_use]
pub fn split_button(main: Button, more: Button, height: f32) -> Div {
    h_flex()
        .flex_none()
        .child(main.dense().h(px(height)).rounded_r_none())
        .child(more.dense().h(px(height)).rounded_l_none().border_l_0())
}

/// Which half of a [`compact`] split button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    /// The action.
    Main,
    /// The chevron that opens its menu.
    More,
}

/// One half of a [`compact`] split button: `button` at
/// [`crate::nested::BAR_CONTROL`], its seam's corners squared, inside a
/// [`crate::nested::hit_zone`] that reaches the 28 px floor. Put the half's
/// click (and any press listener) on the returned zone, not on `button`;
/// its tooltip, probe and selector stay on `button`.
#[must_use]
pub fn compact_half(id: impl Into<ElementId>, button: Button, half: Half) -> Stateful<Div> {
    use crate::nested::InBar as _;
    let button = match half {
        Half::Main => button.in_bar().rounded_r_none(),
        Half::More => button.in_bar().rounded_l_none().border_l_0(),
    };
    crate::nested::hit_zone(id, crate::nested::BAR_CONTROL).child(button)
}

/// A split button for a bar of tabs, such as the dock's, from two
/// [`compact_half`]s: both halves at the small step, which is that tall
/// with a label and without one, so they keep one height and baseline. A
/// key chord crowds a half this short: put it in the half's tooltip.
#[must_use]
pub fn compact(main: Stateful<Div>, more: Stateful<Div>) -> Div {
    h_flex().flex_none().child(main).child(more)
}

#[cfg(test)]
mod tests;
