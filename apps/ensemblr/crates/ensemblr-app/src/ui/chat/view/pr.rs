//! The pull request's status band, compact, at the chat tab strip's end
//! while the right panel doesn't show (Ensemblr 0.2's header button): the
//! band's own pieces (`ui::review::checks::compact`), its rules from
//! `model::review::checks`; only the layout differs. With the panel shown,
//! the band sits over its tabs instead.

use ensemblr_client::ChecksView;
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Styled as _, Window,
};
use gpui_component::{ActiveTheme as _, h_flex};

use super::ChatTabsView;
use crate::state::review::ReviewState;

/// What the compact band shows from the review side: the pull request and
/// whether a request is on its way.
type Seen = (Option<Box<ChecksView>>, bool);

impl ChatTabsView {
    /// Follows `review`, drawing again only when what the compact band
    /// shows changed: the review side notifies for every diff and comment.
    pub(super) fn watch_pr(
        review: &Entity<ReviewState>,
        cx: &mut Context<'_, Self>,
    ) -> gpui::Subscription {
        let mut seen: Option<Seen> = None;
        cx.observe(review, move |_, review, cx| {
            let state = review.read(cx);
            let now = (state.shown().checks.clone(), state.busy());
            if seen.as_ref() != Some(&now) {
                seen = Some(now);
                cx.notify();
            }
        })
    }

    /// The compact band, while the right panel doesn't show and the
    /// Workspace's repository is on GitHub; framed as the strip is, its
    /// hairline under it.
    pub(super) fn pr_compact(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let review = self.review.as_ref()?;
        let saved = self.layout.read(cx).saved();
        let shows = crate::model::layout::right_shows(
            window.viewport_size().width.as_f32(),
            saved.sidebar_width,
            (saved.open.sidebar, saved.open.right_panel),
        );
        if shows {
            return None;
        }
        let checks = review.read(cx).shown().checks.clone()?;
        let working = crate::ui::review::agents_working(review, cx);
        let band = crate::ui::review::checks::compact(review, &checks, working, cx)?;
        Some(
            h_flex()
                .h_full()
                .flex_none()
                .items_center()
                .pr_2()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(band)
                .into_any_element(),
        )
    }
}
