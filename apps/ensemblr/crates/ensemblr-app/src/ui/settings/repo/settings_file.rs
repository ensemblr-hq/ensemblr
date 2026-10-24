//! Repository → Settings file: the root checkout's stranded edits, Preview
//! merge, Publish onto a Workspace, then, confirmed apart, Restore the
//! checkout's copy (phase 15 §1.10, §2.6, Builder A).

use gpui::{AnyView, App, Window};

use super::super::pane::{Blank, PaneContext};

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = (context, window);
    Blank::view(cx)
}
