//! Repository → Environment: the Project's variables, Personal, secret
//! ones in phase 14's store; Infisical's names read-only; the committed
//! `environment_variables`, which does nothing (phase 15 §1.10, Builder A).

use gpui::{AnyView, App, Window};

use super::super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
