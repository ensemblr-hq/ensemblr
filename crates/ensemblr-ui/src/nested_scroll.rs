//! A scroll box inside a page that scrolls too, such as Settings' model
//! list. GPUI hands a wheel to every scroll box under the pointer and none
//! stops it, so the list and the page move together. [`contain`] keeps the
//! wheel in the box while the box can still move that way, and lets it
//! through to the page at the box's ends.
//!
//! It works because an element's own scroll listener runs before its
//! `on_scroll_wheel` handlers, and both before its parents': by the time
//! [`contain`] runs, the box has taken the delta, and the page hasn't.

use gpui::{App, Pixels, ScrollHandle, ScrollWheelEvent, Window, px};

/// An `on_scroll_wheel` handler for the box `handle` tracks: it stops the
/// wheel from reaching the page when the box moved for it.
///
/// ```ignore
/// div().id("list").overflow_y_scroll().track_scroll(&handle)
///     .on_scroll_wheel(nested_scroll::contain(handle.clone()))
/// ```
pub fn contain(handle: ScrollHandle) -> impl Fn(&ScrollWheelEvent, &mut Window, &mut App) {
    move |event, window, cx| {
        let delta = event.delta.pixel_delta(window.line_height());
        // A box that scrolls only up and down takes a sideways wheel as one.
        let delta = if delta.y == px(0.) { delta.x } else { delta.y };
        let now = handle.offset().y;
        if moved(now - delta, delta, handle.max_offset().y) {
            cx.stop_propagation();
        }
    }
}

/// Whether a box at `before` (0 at the top, `-max` at the bottom) moves
/// when it takes `delta`: whether it had room left that way.
#[must_use]
pub fn moved(before: Pixels, delta: Pixels, max: Pixels) -> bool {
    let max = max.max(px(0.));
    let clamp = |offset: Pixels| offset.max(-max).min(px(0.));
    clamp(before + delta) != clamp(before)
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render,
        ScrollDelta, ScrollHandle, ScrollWheelEvent, StatefulInteractiveElement as _, Styled as _,
        TestAppContext, TouchPhase, Window, div, point, px,
    };

    use super::{contain, moved};

    /// A 200 px page that scrolls, holding a 100 px box that scrolls 300 px
    /// of rows, 100 px down the page.
    struct Page {
        outer: ScrollHandle,
        inner: ScrollHandle,
        contained: bool,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let inner = div()
                .id("inner")
                .h(px(100.))
                .overflow_y_scroll()
                .track_scroll(&self.inner)
                .children((0..10).map(|_| div().h(px(40.))));
            let inner = if self.contained {
                inner.on_scroll_wheel(contain(self.inner.clone()))
            } else {
                inner
            };
            div()
                .id("outer")
                .size(px(200.))
                .overflow_y_scroll()
                .track_scroll(&self.outer)
                .child(div().h(px(100.)))
                .child(inner)
                .child(div().h(px(400.)))
        }
    }

    /// The page's and the box's offsets after `wheels` wheels of 30 px down
    /// over the box.
    fn wheel(cx: &mut TestAppContext, contained: bool, wheels: usize) -> (f32, f32) {
        let (outer, inner) = (ScrollHandle::new(), ScrollHandle::new());
        let page = (outer.clone(), inner.clone());
        let (_, cx) = cx.add_window_view(move |_, _| Page {
            outer: page.0,
            inner: page.1,
            contained,
        });
        cx.run_until_parked();
        for _ in 0..wheels {
            // Over the box wherever the page has scrolled to: its top edge
            // at most 100 px up, it stays under y 150 until then.
            cx.simulate_event(ScrollWheelEvent {
                position: point(px(10.), px(150.) + outer.offset().y.max(px(-50.))),
                delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Moved,
            });
            cx.run_until_parked();
        }
        (f32::from(outer.offset().y), f32::from(inner.offset().y))
    }

    #[gpui::test]
    fn a_wheel_over_a_box_with_room_moves_the_box_alone(cx: &mut TestAppContext) {
        assert_eq!(wheel(cx, true, 1), (0., -30.));
    }

    #[gpui::test]
    fn without_it_the_page_moves_with_the_box(cx: &mut TestAppContext) {
        let (outer, inner) = wheel(cx, false, 1);
        assert_eq!(inner, -30.);
        assert!(outer < 0., "the page stayed put: {outer}");
    }

    #[gpui::test]
    fn at_the_box_s_end_the_wheel_goes_on_to_the_page(cx: &mut TestAppContext) {
        // Ten wheels take the box to its end, 300 px; the eleventh moves the
        // page.
        let (outer, inner) = wheel(cx, true, 11);
        assert_eq!(inner, -300.);
        assert!(outer < 0., "the page stayed put: {outer}");
    }

    #[test]
    fn a_box_with_room_below_keeps_a_wheel_down() {
        assert!(moved(px(0.), px(-40.), px(200.)));
        assert!(moved(px(-180.), px(-40.), px(200.)));
    }

    #[test]
    fn a_box_at_its_end_lets_the_wheel_through_to_the_page() {
        assert!(!moved(px(-200.), px(-40.), px(200.)));
        assert!(!moved(px(0.), px(40.), px(200.)));
    }

    #[test]
    fn a_box_that_doesnt_scroll_never_keeps_the_wheel() {
        assert!(!moved(px(0.), px(-40.), px(0.)));
        assert!(!moved(px(0.), px(40.), px(0.)));
    }

    #[test]
    fn a_box_part_way_keeps_a_wheel_up() {
        assert!(moved(px(-100.), px(40.), px(200.)));
    }
}
