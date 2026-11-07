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
    use gpui::px;

    use super::moved;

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
