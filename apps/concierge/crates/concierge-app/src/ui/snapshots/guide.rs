//! The scenes the guides' pictures come from, for the screens, menus and
//! states no other scene shows: one file per area, each shot at 1440 by 900
//! unless its own window is smaller.

use gpui::{InputEvent as _, Point, ScrollDelta, ScrollEvent, TouchPhase, px};
use gpui_component::ThemeMode;

use super::surfaces::{Opened, open_main_size};
use crate::state::app::AppState;

pub(super) mod automations;
pub(super) mod banners;
pub(super) mod composer;
pub(super) mod main_window;
pub(super) mod menus;
pub(super) mod settings;
pub(super) mod task;

/// The size of a guide's window.
const SIZE: (f32, f32) = (1440., 900.);

/// Opens the Main window at [`SIZE`] in `mode`'s theme, after `prepare` has
/// filled the app. Returns it.
fn open(
    mode: ThemeMode,
    prepare: impl FnOnce(&mut AppState, &mut gpui::Context<'_, AppState>),
) -> Opened {
    open_main_size(mode, SIZE, prepare)
}

/// Turns the wheel over `(x, y)` in `opened` until what is under it moved
/// `by` pixels further down, or reached its end.
fn scroll(opened: &mut Opened, (x, y): (f32, f32), by: f32) {
    let wheel = ScrollEvent {
        position: Point::new(px(x), px(y)),
        delta: ScrollDelta::Pixels(Point::new(px(0.), px(-by))),
        touch_phase: TouchPhase::Moved,
        ..ScrollEvent::default()
    };
    opened
        .cx
        .update_window(opened.window, |_, window, cx| {
            window.dispatch_event(wheel.to_platform_input(), cx);
        })
        .unwrap();
    opened.redraw();
}
