//! The sidebar (phase 7, Builder B; the design language, §3.5): New
//! workspace and search, Board, History and Needs you, then the Projects
//! and their Workspaces in a virtualized list (only what is on screen
//! renders), and the footer's health. It reads summaries only (ADR 0108).

use gpui::{Context, Entity, IntoElement, Render, Window};

use crate::state::app::AppState;
use crate::state::layout::Layout;

/// The sidebar's view.
pub(crate) struct Sidebar {
    app: Entity<AppState>,
    layout: Entity<Layout>,
}

impl Sidebar {
    /// The sidebar of `app`, in `layout`'s order and collapse.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        _: &mut Context<'_, Self>,
    ) -> Self {
        Self { app, layout }
    }

    /// Focuses the filter field: `SearchWorkspaces`, and the bench's typing
    /// target (phase 7 Q6).
    #[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
    pub(crate) fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let _ = (window, cx);
        unimplemented!("phase 7, Builder B")
    }
}

impl Render for Sidebar {
    /// Phase 7 step 0 draws nothing; Builder B draws the sidebar.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
