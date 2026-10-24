//! Appearance: the theme, the colour-blind palette, increased contrast,
//! reduced motion, the code theme with its preview, fonts, Markdown, the
//! title bar and the terminal (phase 15 §1.2, §1.9, Builder C).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
