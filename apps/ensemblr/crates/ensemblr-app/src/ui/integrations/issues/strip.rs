//! The strip of filters in Linear's toolbar. It scrolls sideways, so a
//! language whose filter words run long never pushes the actions off the
//! window, and it keeps the filter that holds the keyboard in view. Among
//! repositories the second filter gives way first, and a fade at the end says
//! there is more to scroll to.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Div, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled, Subscription,
    Window, div, linear_color_stop, linear_gradient, px,
};
use gpui_component::{ActiveTheme as _, h_flex};

/// How many filters the strip holds.
pub(super) const FILTERS: usize = 5;

/// Which filter gives way in a narrow strip: the team and repository one,
/// whose words run longest and whose tooltip says them whole.
const YIELDING: usize = 1;

/// The least that filter is cut to, its caret included.
const YIELDS_TO: f32 = 96.;

/// How wide the fade is at an edge the filters run past.
const EDGE_FADE: f32 = 24.;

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
    ///
    /// With `yields`, for a strip that lists repositories, whose names run
    /// long, the filters stand closer, the second one shrinks before the strip
    /// scrolls, and the edges fade where filters are cut. `cx` gives the fades
    /// their ground.
    pub(super) fn render(
        &self,
        filters: [Option<AnyElement>; FILTERS],
        yields: bool,
        cx: &App,
    ) -> impl IntoElement {
        let start = -self.scroll.offset().x;
        let end = self.scroll.max_offset().x;
        let row = h_flex()
            .id("linear-filters")
            .w_full()
            .when(!yields, Styled::gap_2)
            .when(yields, Styled::gap_0p5)
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            .children(
                filters
                    .into_iter()
                    .zip(&self.slots)
                    .enumerate()
                    .filter_map(|(index, (filter, slot))| Some((index, filter?, slot)))
                    .map(|(index, filter, slot)| {
                        let shrinks = yields && index == YIELDING;
                        div()
                            .when(!shrinks, Styled::flex_none)
                            .when(shrinks, |slot| slot.flex_shrink(1.).min_w(px(YIELDS_TO)))
                            .debug_selector(move || format!("issues-filter-{index}"))
                            .track_focus(slot)
                            .child(filter)
                            .into_any_element()
                    }),
            );
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .child(row)
            .when(yields && start > px(1.), |strip| {
                strip.child(edge_fade(false, cx))
            })
            .when(yields && start < end - px(1.), |strip| {
                strip.child(edge_fade(true, cx))
            })
    }
}

/// Returns the fade over the strip's right edge, or its left one unless
/// `right`, into the ground `cx` gives. The pointer goes through it.
fn edge_fade(right: bool, cx: &App) -> Div {
    let ground = cx.theme().background;
    let (from, to) = if right {
        (ground.opacity(0.), ground)
    } else {
        (ground, ground.opacity(0.))
    };
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(EDGE_FADE))
        .map(|edge| if right { edge.right_0() } else { edge.left_0() })
        .bg(linear_gradient(
            90.,
            linear_color_stop(from, 0.),
            linear_color_stop(to, 1.),
        ))
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div,
        px,
    };

    use super::{FILTERS, FilterStrip, YIELDING, YIELDS_TO};

    struct Host {
        strip: FilterStrip,
        yields: bool,
    }

    impl Render for Host {
        /// A strip of five 120 px filters in a 300 px window, drawn in `window`
        /// with `cx`.
        fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            self.strip.follow_focus(window, cx);
            let filters =
                std::array::from_fn(|_| Some(div().w(px(120.)).h(px(20.)).into_any_element()));
            div()
                .w(px(300.))
                .child(self.strip.render(filters, self.yields, cx))
        }
    }

    #[gpui::test]
    fn the_filter_that_takes_the_keyboard_is_scrolled_into_view(cx: &mut TestAppContext) {
        let (host, cx) = cx.add_window_view(|_, cx| Host {
            strip: FilterStrip::new(cx),
            yields: false,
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

    #[gpui::test]
    fn among_repositories_the_second_filter_gives_way_before_the_strip_scrolls(
        cx: &mut TestAppContext,
    ) {
        let (_, cx) = cx.add_window_view(|_, cx| Host {
            strip: FilterStrip::new(cx),
            yields: true,
        });
        cx.run_until_parked();
        let width = |cx: &mut gpui::VisualTestContext, selector| {
            cx.debug_bounds(selector).map(|bounds| bounds.size.width)
        };
        assert_eq!(YIELDING, 1);
        assert_eq!(width(cx, "issues-filter-1"), Some(px(YIELDS_TO)));
        assert_eq!(width(cx, "issues-filter-2"), Some(px(120.)));
    }
}
