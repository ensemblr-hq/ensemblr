//! The cards that take the composer's place while the agent waits for the
//! user (phase 8, Builder B; DL §4.1; the plan's §1.3): a permission
//! request, one at a time ("1 of 3"), with Allow, Allow for this session
//! and Deny; and Questions, with Concierge's keys (digits pick, ↑/↓ move,
//! Space toggles, ↵ goes on and finally sends, ←/→/⇥ step, N notes, Esc
//! twice declines, ⌘↵ submits). The draft stays in `AppState`. Phase 12
//! reuses the question card. Its own private views go in `attention/`.

use gpui::{App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Window};

use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;

/// The card for what `timeline`'s Session waits on.
pub(crate) struct AttentionCard {
    app: Entity<AppState>,
    timeline: Entity<SessionTimeline>,
    focus: FocusHandle,
}

impl AttentionCard {
    /// The card of `timeline`'s Session, answering through `app`'s client.
    pub(crate) fn new(
        app: Entity<AppState>,
        timeline: Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            app,
            timeline,
            focus: cx.focus_handle(),
        }
    }

    /// The state it answers through.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The timeline whose Session it answers for.
    pub(crate) const fn timeline(&self) -> &Entity<SessionTimeline> {
        &self.timeline
    }
}

impl Focusable for AttentionCard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for AttentionCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
