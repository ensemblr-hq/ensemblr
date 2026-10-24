//! Shortcuts: the shortcut reference, the same table as the ⌘/ dialog (B's
//! `ui::shortcuts`), read-only (phase 15 §1.8, Builder C).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
