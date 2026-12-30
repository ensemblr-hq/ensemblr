//! How the timeline hears its list scroll: which rows are in view, whether
//! it follows the bottom, and that a window without the newest entries
//! never stays pinned to its end.

use std::ops::Range;

use gpui::{Context, ListScrollEvent, ListState};

use super::SessionTimeline;

impl SessionTimeline {
    /// Hears the list scroll: whether the user left the bottom, and where
    /// the view is, which may want a page.
    ///
    /// The list is borrowed while it calls the handler, so the timeline
    /// only notes the event there and reads pages later.
    pub(super) fn watch_scrolling(&self, cx: &mut Context<'_, Self>) {
        let this = cx.weak_entity();
        self.list.set_scroll_handler(move |event, _, cx| {
            if let Some(timeline) = this.upgrade()
                && timeline.read(cx).hears_more_than_rows(event)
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

    /// Notes the rows `event` shows, in place: they are never drawn, so
    /// they need no update. Returns whether the event also changes what
    /// [`Self::scrolled`] acts on: following, a stalled page, the pin or a
    /// page to ask for.
    ///
    /// gpui-fast takes a wheel during which any entity was updated for a
    /// change of what it scrolled, and paints the rows again rather than
    /// moving the ones it drew. A fling crosses a row in most frames.
    fn hears_more_than_rows(&self, event: &ListScrollEvent) -> bool {
        let (visible, following) = self.scroll_view(event);
        self.visible.replace(visible);
        self.stalled
            || following != self.following
            || self.pinned_short(event)
            || self.page_wanted().is_some()
    }

    /// Takes in what `event` changed beyond the rows in view, which
    /// [`Self::hears_more_than_rows`] noted, and asks for a page if the
    /// view wants one. `cx` redraws the timeline when following changed, and
    /// after a page that failed, for a short view to ask for it again.
    ///
    /// The unpinning is deferred because the list is borrowed while its
    /// scroll handler runs.
    fn scrolled(&mut self, event: &ListScrollEvent, cx: &mut Context<'_, Self>) {
        let (_, following) = self.scroll_view(event);
        if std::mem::take(&mut self.stalled) {
            cx.notify();
        }
        if following != self.following {
            self.following = following;
            if following {
                self.below = 0;
            }
            cx.notify();
        }
        if self.pinned_short(event) {
            let list = self.list.clone();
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
        self.visible.borrow().clone().unwrap_or(rows..rows)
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
