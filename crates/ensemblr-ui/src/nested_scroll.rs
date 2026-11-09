//! A scroll box inside a page that scrolls too, such as Settings' model
//! list. GPUI hands a wheel to every scroll box under the pointer and none
//! stops it, so the list and the page move together. [`contain`] keeps the
//! wheel in the box while the box moves for it, and lets it through to the
//! page at the box's ends.
//!
//! Every listener sees a wheel in the capture phase before any sees it
//! bubble, and an element's own scroll listener bubbles before its
//! `on_scroll` handlers, both before its parents'. So [`Contain::watch`]
//! notes where the box stands as the wheel comes in, and by the time
//! [`Contain::wheel`] runs the box has taken the delta, or left it at its
//! end, and the page hasn't. The box's offset is all it compares: GPUI
//! adds a wheel to it even past the end and clamps it when laying out,
//! while gpui-fast leaves it as it was when the box can't move.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, DispatchPhase, IntoElement, Pixels, ScrollEvent, ScrollHandle, Styled as _, Window,
    canvas, px,
};

/// Keeps a wheel in the scroll box a [`ScrollHandle`] tracks while the box
/// moves for it. Make one per render, then draw [`Contain::watch`] in the
/// same window and give the box [`Contain::wheel`] as its `on_scroll`:
///
/// ```ignore
/// let contain = nested_scroll::contain(handle.clone());
/// div()
///     .child(div().id("list").overflow_y_scroll().track_scroll(&handle)
///         .on_scroll(contain.wheel()))
///     .child(contain.watch())
/// ```
#[derive(Debug)]
pub struct Contain {
    handle: ScrollHandle,
    /// Where the box stood as the wheel being handed out came in.
    before: Rc<Cell<Pixels>>,
}

/// A [`Contain`] for the box `handle` tracks.
#[must_use]
pub fn contain(handle: ScrollHandle) -> Contain {
    Contain {
        handle,
        before: Rc::default(),
    }
}

impl Contain {
    /// An empty element that notes where the box stands before a wheel
    /// reaches it. Draw it anywhere in the box's window, beside the box.
    #[must_use]
    pub fn watch(&self) -> impl IntoElement + use<> {
        let (handle, before) = (self.handle.clone(), self.before.clone());
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        before.set(handle.offset().y);
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    /// The box's `on_scroll` handler: it stops the wheel from reaching the
    /// page when the box moved for it.
    pub fn wheel(&self) -> impl Fn(&ScrollEvent, &mut Window, &mut App) + use<> {
        let (handle, before) = (self.handle.clone(), self.before.clone());
        move |_, _, cx| {
            if moved(before.get(), handle.offset().y, handle.max_offset().y) {
                cx.stop_propagation();
            }
        }
    }
}

/// Whether a box that scrolls `max` (0 at the top, `-max` at the bottom)
/// moved from `before` to `now`. Either may run past an end until the box
/// is laid out again, which clamps it.
#[must_use]
pub fn moved(before: Pixels, now: Pixels, max: Pixels) -> bool {
    let max = max.max(px(0.));
    let clamp = |offset: Pixels| offset.max(-max).min(px(0.));
    clamp(now) != clamp(before)
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render,
        ScrollDelta, ScrollEvent, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
        TestAppContext, TouchPhase, Window, div, point, px,
    };

    use super::{Contain, contain, moved};

    /// A 200 px page that scrolls, holding a 100 px box that scrolls 300 px
    /// of rows, 100 px down the page.
    struct Page {
        outer: ScrollHandle,
        inner: ScrollHandle,
        contained: bool,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let contain = self.contained.then(|| contain(self.inner.clone()));
            let inner = div()
                .id("inner")
                .h(px(100.))
                .overflow_y_scroll()
                .track_scroll(&self.inner)
                .children((0..10).map(|_| div().h(px(40.))));
            let inner = match &contain {
                Some(contain) => inner.on_scroll(contain.wheel()),
                None => inner,
            };
            div()
                .id("outer")
                .size(px(200.))
                .overflow_y_scroll()
                .track_scroll(&self.outer)
                .child(div().h(px(100.)))
                .child(inner)
                .child(div().h(px(400.)))
                .children(contain.as_ref().map(Contain::watch))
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
            cx.simulate_event(ScrollEvent {
                position: point(px(10.), px(150.) + outer.offset().y.max(px(-50.))),
                delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Moved,
                ..Default::default()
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
        assert!(moved(px(-180.), px(-220.), px(200.)));
    }

    #[test]
    fn a_box_at_its_end_lets_the_wheel_through_to_the_page() {
        // Left where it was, as gpui-fast does, or pushed past the end, as
        // GPUI does until it lays the box out.
        assert!(!moved(px(-200.), px(-200.), px(200.)));
        assert!(!moved(px(-200.), px(-240.), px(200.)));
        assert!(!moved(px(0.), px(40.), px(200.)));
    }

    #[test]
    fn a_box_that_doesnt_scroll_never_keeps_the_wheel() {
        assert!(!moved(px(0.), px(-40.), px(0.)));
        assert!(!moved(px(0.), px(40.), px(0.)));
    }

    #[test]
    fn a_box_part_way_keeps_a_wheel_up() {
        assert!(moved(px(-100.), px(-60.), px(200.)));
    }
}
