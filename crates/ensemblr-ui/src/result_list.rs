//! A search dialog's results: a list under a rule, running to the dialog's
//! foot in whole rows.

use gpui::{Div, IntoElement, ParentElement as _, Pixels, Styled as _, div, px};

use crate::dialog::RING_ROOM;

/// The room above a list's first row and below its last ([`list`]).
pub const LIST_INSET: f32 = crate::space::INLINE;

/// `list` as a dialog's results under a rule, running to the dialog's
/// foot: [`LIST_INSET`] above its first row, and below its last to the
/// dialog's edge, the body's [`RING_ROOM`] counted. The dialog sets no
/// bottom inset of its own ([`crate::dialog::at_foot`]). The list clips its
/// rows at its own edges, so a row scrolled half out is cut there, inside the
/// inset; give it [`list_height`].
pub fn list(list: impl IntoElement) -> Div {
    div()
        .w_full()
        .pt(px(LIST_INSET))
        .pb(px(LIST_INSET - RING_ROOM))
        .child(list)
}

/// A list's height: `count` rows `row` tall, at most `most` of them, so it
/// shows whole rows and never a sliced one.
#[must_use]
pub fn list_height(count: usize, row: f32, most: usize) -> Pixels {
    let rows = u16::try_from(count.min(most)).unwrap_or(u16::MAX);
    px(row * f32::from(rows))
}
