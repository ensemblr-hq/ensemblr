//! The strip of filters in Linear's toolbar. It scrolls sideways, so a
//! language whose filter words run long never pushes the actions off the
//! window, and it keeps the filter that holds the keyboard in view.

use gpui::{
    AnyElement, App, Context, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div,
};
use gpui_component::h_flex;

/// How many filters the strip holds.
pub(super) const FILTERS: usize = 5;

/// The strip's scroll and one focus slot per filter.
pub(super) struct FilterStrip {
    scroll: ScrollHandle,
    slots: [FocusHandle; FILTERS],
    following: Vec<Subscription>,
}

impl FilterStrip {
    /// A strip whose slots belong to the view `cx` is for.
    pub(super) fn new<T: 'static>(cx: &mut Context<'_, T>) -> Self {
        Self {
            scroll: ScrollHandle::new(),
            slots: std::array::from_fn(|_| cx.focus_handle()),
            following: Vec::new(),
        }
    }

    /// Scrolls a filter into view when it, or anything inside it, takes the
    /// keyboard. Does nothing after the first call.
    ///
    /// `window` and `cx` are the ones the view draws in.
    pub(super) fn follow_focus(&mut self, window: &mut Window, cx: &mut App) {
        if !self.following.is_empty() {
            return;
        }
        self.following = self
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let scroll = self.scroll.clone();
                window.on_focus_in(slot, cx, move |window, _| {
                    scroll.scroll_to_item(index);
                    window.refresh();
                })
            })
            .collect();
    }

    /// The strip drawing `filters` in their slots, in order; a slot with no
    /// filter draws nothing, so its gap goes with it.
    pub(super) fn render(&self, filters: [Option<AnyElement>; FILTERS]) -> impl IntoElement {
        h_flex()
            .id("linear-filters")
            .flex_1()
            .min_w_0()
            .gap_2()
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            .children(
                filters
                    .into_iter()
                    .zip(&self.slots)
                    .enumerate()
                    .filter_map(|(index, (filter, slot))| Some((index, filter?, slot)))
                    .map(|(index, filter, slot)| {
                        div()
                            .flex_none()
                            .debug_selector(move || format!("issues-filter-{index}"))
                            .track_focus(slot)
                            .child(filter)
                            .into_any_element()
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div,
        px,
    };

    use super::{FILTERS, FilterStrip};

    struct Host {
        strip: FilterStrip,
    }

    impl Render for Host {
        /// A strip of five 120 px filters in a 300 px window.
        fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            self.strip.follow_focus(window, cx);
            let filters =
                std::array::from_fn(|_| Some(div().w(px(120.)).h(px(20.)).into_any_element()));
            div().w(px(300.)).child(self.strip.render(filters))
        }
    }

    #[gpui::test]
    fn the_filter_that_takes_the_keyboard_is_scrolled_into_view(cx: &mut TestAppContext) {
        let (host, cx) = cx.add_window_view(|_, cx| Host {
            strip: FilterStrip::new(cx),
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        assert_eq!(
            host.read_with(cx, |host, _| host.strip.scroll.offset().x),
            px(0.)
        );

        let last = host.read_with(cx, |host, _| host.strip.slots[FILTERS - 1].clone());
        cx.update(|window, cx| window.focus(&last, cx));
        cx.run_until_parked();
        for _ in 0..4 {
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
            cx.run_until_parked();
        }

        assert!(host.read_with(cx, |host, _| host.strip.scroll.offset().x) < px(0.));
    }
}
