//! What both apps' view tests do with a test window.

use gpui::{
    FocusHandle, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, VisualTestContext,
};

/// WCAG 2's contrast ratio between two opaque colours, each as red, green and
/// blue from 0 to 255.
#[cfg(test)]
pub(crate) fn contrast(one: [f64; 3], other: [f64; 3]) -> f64 {
    let luminance = |color: [f64; 3]| {
        let [red, green, blue] = color.map(|channel| {
            let value = channel / 255.;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// Lets `cx`'s app settle, then draws its window, so what a test reads next
/// is what a person would see.
pub fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Clicks the middle of what `selector` names in `cx`'s window, then draws.
///
/// # Panics
///
/// When nothing draws under `selector`.
pub fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("nothing at {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    draw(cx);
}

/// Presses and lets go of the left button at `position` in `cx`'s window as
/// the `count`th click of a run, which [`click`] can't say, then lets the app
/// settle.
pub fn click_as(position: Point<Pixels>, count: usize, cx: &mut VisualTestContext) {
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: count,
    });
    cx.run_until_parked();
}

/// Presses and lets go of `key` in `cx`'s window, as a keyboard does, then
/// draws: GPUI clicks what the keyboard is on at the release, which
/// `simulate_keystrokes` doesn't send.
///
/// # Panics
///
/// When `key` isn't a keystroke.
pub fn press(key: &'static str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap_or_else(|error| panic!("{key}: {error}")),
    });
    draw(cx);
}

/// Presses `key` in `cx`'s window until focus comes back round, at most
/// `presses` times, and returns each stop there in order. A control that steps through its own parts on
/// Tab keeps the keyboard for a few presses; the walk goes on until the
/// keyboard leaves it. Where the keyboard started needn't be a stop: the
/// cycle is what `key` comes back round to.
///
/// # Panics
///
/// When a press leaves the keyboard on no control.
fn walk(key: &str, presses: usize, cx: &mut VisualTestContext) -> Vec<FocusHandle> {
    let mut stops: Vec<FocusHandle> = Vec::new();
    for _ in 0..presses {
        cx.simulate_keystrokes(key);
        draw(cx);
        let now = cx
            .update(|window, cx| window.focused(cx))
            .unwrap_or_else(|| panic!("a press of {key} leaves the keyboard on a control"));
        if stops.last() == Some(&now) {
            continue;
        }
        if let Some(start) = stops.iter().position(|stop| stop == &now) {
            return stops.split_off(start);
        }
        stops.push(now);
    }
    stops
}

/// Asserts that Tab and Shift+Tab visit the same stops in `cx`'s window, at
/// least `least` of them, each walk at most `presses` presses long. Returns
/// the stops Tab visited, in order.
///
/// # Panics
///
/// When Tab reaches fewer stops, or Shift+Tab visits other ones.
pub fn walks_both_ways(
    presses: usize,
    least: usize,
    cx: &mut VisualTestContext,
) -> Vec<FocusHandle> {
    let forward = walk("tab", presses, cx);
    assert!(
        forward.len() >= least,
        "Tab reached {} controls, expected at least {least}",
        forward.len()
    );
    let backward = walk("shift-tab", presses, cx);
    assert_eq!(
        forward.len(),
        backward.len(),
        "Shift+Tab visits another number of controls"
    );
    assert!(
        forward.iter().all(|stop| backward.contains(stop)),
        "Shift+Tab visits other controls"
    );
    forward
}
