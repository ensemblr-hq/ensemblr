//! Experimental (phase 15 §1.2, Builder C): run scripts after setup and
//! developer mode.

use gpui::{AnyView, App, Window};

use super::pane::PaneContext;
use super::row::form::FormPane;
use crate::model::settings::Pane;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = context;
    FormPane::view(Pane::Experimental, window, cx)
}
