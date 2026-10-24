//! Integrations: dictation, and phase 14's Linear and Infisical accounts,
//! whose body phase 14 brings here (phase 15 §1.2, Builder C hosts it).

use gpui::{AnyView, App, Window};

use super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
