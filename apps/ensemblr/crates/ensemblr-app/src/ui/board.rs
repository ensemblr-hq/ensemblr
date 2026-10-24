//! The Board (phase 7, Builder B; the design language, §3.4): five
//! columns, each a virtualized list of cards in the daemon's order, drag
//! and keyboard moves through `SetColumn`, and the card menu from the
//! command table. The app holds no Board state of its own (ADR 0105).

use gpui::{Context, Entity, IntoElement, Render, Window};

use crate::state::app::AppState;

/// The Board's view.
pub(crate) struct BoardView {
    app: Entity<AppState>,
}

impl BoardView {
    /// The Board of `app`'s Workspaces.
    pub(crate) fn new(app: Entity<AppState>, _: &mut Context<'_, Self>) -> Self {
        Self { app }
    }
}

impl Render for BoardView {
    /// Phase 7 step 0 draws nothing; Builder B draws the Board.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
