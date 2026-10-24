//! Repository → Git: the branch, prefix, remote, archive, merge and push
//! keys and the files to copy, Personal over the user's defaults and under
//! the committed file (phase 15 §1.10, Builder A).

use gpui::{AnyView, App, Window};

use super::super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
