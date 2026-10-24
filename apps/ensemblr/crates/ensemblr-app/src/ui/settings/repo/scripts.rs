//! Repository → Scripts: `[scripts]` written onto the live Workspace named
//! in Writes to, with a diagnostic per key; with none live, why not (phase
//! 15 §1.10, Builder A).

use gpui::{AnyView, App, Window};

use super::super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
