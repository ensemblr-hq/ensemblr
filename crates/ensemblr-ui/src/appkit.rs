//! The AppKit window behind a GPUI window, on macOS, for what GPUI has no API
//! for: where an overlay goes, how it grows, and the blur behind a window
//! (ADR 0063).

use std::ptr::NonNull;

use gpui::Window;
use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindow};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The `NSWindow` behind `window`. `None` when it isn't an AppKit one, as in
/// tests.
#[must_use]
pub fn native_window(window: &Window) -> Option<Retained<NSWindow>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    view(handle.ns_view).window()
}

/// The `NSView` GPUI draws a window into.
#[expect(
    unsafe_code,
    reason = "raw-window-handle hands the NSView over as a raw pointer"
)]
fn view<'a>(pointer: NonNull<std::ffi::c_void>) -> &'a NSView {
    // SAFETY: an AppKit window handle's `ns_view` points to the live NSView
    // of the window it came from, which outlives this call.
    unsafe { pointer.cast::<NSView>().as_ref() }
}
