//! Harnesses (`app.providers` in the file; phase 15 Q1): one tab each for
//! Claude Code, Codex and Pi, with the executable and its source, Claude
//! Code's sub-agents, and the read-only tools (phase 15 §1.2, Builder C).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
