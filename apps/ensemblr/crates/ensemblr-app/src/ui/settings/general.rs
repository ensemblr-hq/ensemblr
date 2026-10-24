//! General: the composer, the timeline, the language, notifications,
//! power, updates, the compute queue, the default Permission mode, the
//! root directory, open at login, and the version (phase 15 §1.2, Builder
//! C).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
