//! Repository → Secrets: phase 14's body, hosted here (phase 15 §1.10).

use gpui::{AnyView, App, Window};

use super::super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
