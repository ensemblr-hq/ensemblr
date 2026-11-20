//! How the timeline hears its list scroll: which rows are in view, whether
//! it follows the bottom, and that a window without the newest entries
//! never stays pinned to its end.

use std::ops::Range;

use gpui::{Context, ListScrollEvent, ListState};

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

    /// The window's rows `event` shows, `None` at the bottom it follows,
    /// and whether the timeline follows the bottom after it. The event
    /// tells the rows in view before it scrolled: a flick to the bottom
    /// would still say the rows it left.
    fn scroll_view(&self, event: &ListScrollEvent) -> (Option<Range<usize>>, bool) {
        let lead = usize::from(self.shown.older);
        let rows = self.window.rows().len();
        let start = event.visible_range.start.saturating_sub(lead).min(rows);
        let end = event
            .visible_range
            .end
            .saturating_sub(lead)
            .clamp(start, rows);
        let following = !event.is_scrolled && self.window.attached();
        ((!following).then_some(start..end), following)
    }

    /// Whether `event` changes what [`Self::scrolled`] notes.
    fn scroll_changes(&self, event: &ListScrollEvent) -> bool {
        let (visible, following) = self.scroll_view(event);
        self.stalled
            || self.visible != visible
            || following != self.following
            || self.pinned_short(event)
    }

    fn scrolled(&mut self, event: &ListScrollEvent, cx: &mut Context<'_, Self>) {
        let (visible, following) = self.scroll_view(event);
        self.visible = visible;
        self.stalled = false;
        if following != self.following {
            self.following = following;
            if following {
                self.below = 0;
            }
            cx.notify();
        }
        if self.pinned_short(event) {
            let list = self.list.clone();
            // The list is borrowed while its scroll handler runs.
            cx.defer(move |_| unpin(&list));
        }
        self.ask_for_pages(cx);
    }

    /// Whether `event` left the list pinned to the end of a window that
    /// doesn't hold the newest entry. The list counts the rows it hasn't
    /// measured as 0 px, so that end is only as far as it measured: pinned
    /// there, the view would jump to the window's last row.
    fn pinned_short(&self, event: &ListScrollEvent) -> bool {
        !event.is_scrolled && !self.window.attached()
    }

    /// The window's rows in view: the bottom until the user scrolls.
    pub(super) fn visible(&self) -> Range<usize> {
        let rows = self.window.rows().len();
        self.visible.clone().unwrap_or(rows..rows)
    }
}

/// Anchors `list`, if it is pinned to its end, where its view is. A
/// bottom-aligned list pins itself whenever its last rows don't fill the
/// view, and pinned, it carries the view down with every row spliced in
/// below.
pub(super) fn unpin(list: &ListState) {
    if list.logical_scroll_top().item_ix >= list.item_count() {
        list.scroll_by(-list.viewport_bounds().size.height);
    }
}
