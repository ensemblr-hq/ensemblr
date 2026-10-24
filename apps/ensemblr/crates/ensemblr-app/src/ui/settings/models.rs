//! Models: the model and thinking level new Sessions and Reviews open on,
//! which models the pickers hide (virtualized), and delegation (phase 15
//! §1.2, Builder C).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
