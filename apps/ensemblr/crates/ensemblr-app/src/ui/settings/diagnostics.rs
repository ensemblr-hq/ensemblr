//! Diagnostics: the setup checks with their fixes (B's `ui::setup`), the
//! daemon's facts, the diagnostics bundle, compacting the store, Re-run
//! wizard (phase 15 §1.11, Builder C).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
