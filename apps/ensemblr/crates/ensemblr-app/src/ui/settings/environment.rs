//! You → Environment: your variables, secret ones kept in phase 14's
//! store, and the documented ones (phase 15 §1.2, Builder C).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
