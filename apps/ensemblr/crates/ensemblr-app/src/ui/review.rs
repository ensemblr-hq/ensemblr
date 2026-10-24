//! Builder C: the review views (plan §3.2, §3.3): the right panel and its
//! All files, Changes and Checks tabs, ⌘P, the code surface (virtualized
//! rows, highlighting off the UI thread, split, wrap, File mode, gaps,
//! words, inline threads and the composer), the Markdown preview, the
//! merge and discard dialogs, and the conflict view. C declares its own
//! submodules here (`ui/review/*.rs`).
//!
//! The Main window shows [`RightPanel`] where phase 7's placeholder tabs
//! are (`ui::main_window::panels::right_panel`): C makes that one-line
//! change in `ui/main_window.rs`, with the window's `ReviewState` and its
//! activation hook (`Client::app_focused`), and nothing else there.
#![expect(dead_code, reason = "step 0: Builder C writes the views")]

use gpui::{Context, Entity, IntoElement, Render, Window};

use crate::state::review::ReviewState;

/// The right panel: its three tabs and the one that shows.
pub(crate) struct RightPanel {
    review: Entity<ReviewState>,
}

impl RightPanel {
    /// The panel for `review`.
    pub(crate) const fn new(review: Entity<ReviewState>, _cx: &mut Context<'_, Self>) -> Self {
        Self { review }
    }
}

impl Render for RightPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
