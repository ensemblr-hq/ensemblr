//! How the timeline hears its list scroll: which rows are in view, and
//! whether it follows the bottom.

use std::ops::Range;

use gpui::{Context, ListScrollEvent};

use super::SessionTimeline;

impl SessionTimeline {
    /// Hears the list scroll: whether the user left the bottom, and where
    /// the view is, which may want a page.
    pub(super) fn watch_scrolling(&self, cx: &mut Context<'_, Self>) {
        let this = cx.weak_entity();
        self.list.set_scroll_handler(move |event, _, cx| {
            // The list is borrowed while it calls this: the timeline only
            // notes the event here and reads pages later. Updated only when
            // the event changes what it notes: gpui-fast takes a wheel that
            // updated an entity for a change, and draws the rows again
            // rather than scrolling the ones it drew.
            if let Some(timeline) = this.upgrade()
                && timeline.read(cx).scroll_changes(event)
            {
                timeline.update(cx, |timeline, cx| timeline.scrolled(event, cx));
            }
        });
    }

    /// The window's rows `event` shows, and whether the timeline follows
    /// the bottom after it.
    fn scroll_view(&self, event: &ListScrollEvent) -> (Range<usize>, bool) {
        let lead = usize::from(self.shown.older);
        let rows = self.window.rows().len();
        let start = event.visible_range.start.saturating_sub(lead).min(rows);
        let end = event
            .visible_range
            .end
            .saturating_sub(lead)
            .clamp(start, rows);
        let following = !event.is_scrolled && self.window.attached();
        (start..end, following)
    }

    /// Whether `event` changes what [`Self::scrolled`] notes.
    fn scroll_changes(&self, event: &ListScrollEvent) -> bool {
        let (visible, following) = self.scroll_view(event);
        self.stalled || self.visible.as_ref() != Some(&visible) || following != self.following
    }

    fn scrolled(&mut self, event: &ListScrollEvent, cx: &mut Context<'_, Self>) {
        let (visible, following) = self.scroll_view(event);
        self.visible = Some(visible);
        self.stalled = false;
        if following != self.following {
            self.following = following;
            if following {
                self.below = 0;
            }
            cx.notify();
        }
        self.ask_for_pages(cx);
    }

    /// The window's rows in view: the bottom until the user scrolls.
    pub(super) fn visible(&self) -> Range<usize> {
        let rows = self.window.rows().len();
        self.visible.clone().unwrap_or(rows..rows)
    }
}
