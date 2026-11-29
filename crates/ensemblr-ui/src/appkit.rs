//! The AppKit window behind a GPUI window, on macOS, for what GPUI has no API
//! for: where an overlay goes, how it grows, and the blur behind a window
//! (ADR 0063).

use std::ptr::NonNull;

use gpui::Window;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSView, NSWindow};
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

/// Hands AppKit the menu titled `title` in the main menu as the Window menu,
/// which is how it lists the open windows there and adds its own Bring All
/// to Front and tiling items.
///
/// GPUI sets the main menu and calls `setWindowsMenu:` only for a menu
/// whose title is literally `Window` (gpui-fast-macos 0.1.14
/// `platform.rs:296`), so an app that translates the title calls this right
/// after every `set_menus`. Does nothing off the main thread or when the bar
/// has no such menu.
///
/// `title` is the Window menu's title as the bar was set with it.
pub fn set_windows_menu(title: &str) {
    let Some(thread) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(thread);
    let Some(bar) = app.mainMenu() else {
        return;
    };
    let windows = (0..bar.numberOfItems())
        .filter_map(|index| bar.itemAtIndex(index))
        .find(|item| item.title().to_string() == title)
        .and_then(|item| item.submenu());
    if let Some(menu) = windows {
        app.setWindowsMenu(Some(&menu));
    }
}
