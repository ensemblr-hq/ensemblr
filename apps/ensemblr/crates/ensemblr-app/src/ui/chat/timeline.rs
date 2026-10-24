//! The virtualized timeline (phase 8, Builder A; the plan's §3.3): a GPUI
//! `list` over [`SessionTimeline`]'s rows, bottom aligned, ≤ 720 wide and
//! centred (`model::layout::TIMELINE_MAX`), each row drawn by Builder B's
//! [`row::row`]; scrolling near the top asks for the next older page;
//! Jump to latest, with the count of new entries, shows while the user is
//! scrolled up. Keys in the `Timeline` context: `PgUp`, `PgDn`, Home, End. The
//! list's root is an accessibility `Log`.
//!
//! `row` and `empty` are Builder B's; the rest of this directory is
//! Builder A's.

pub(crate) mod empty;
pub(crate) mod row;

use gpui::{Context, Entity, IntoElement, Render, Window};

use crate::state::chat::timeline::SessionTimeline;

/// One on-screen tab's timeline.
pub(crate) struct TimelineView {
    timeline: Entity<SessionTimeline>,
}

impl TimelineView {
    /// The view of `timeline`.
    pub(crate) fn new(timeline: Entity<SessionTimeline>, _: &mut Context<'_, Self>) -> Self {
        Self { timeline }
    }

    /// The timeline it shows.
    pub(crate) const fn timeline(&self) -> &Entity<SessionTimeline> {
        &self.timeline
    }
}

impl Render for TimelineView {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
