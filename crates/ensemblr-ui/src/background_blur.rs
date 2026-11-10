//! Blur behind a window's translucent parts, where the desktop offers it.
//!
//! On Linux the compositor blurs, through ext-background-effect-v1, and only
//! behind the shape the app asks for. On macOS the window server blurs
//! behind the whole of a transparent window once it is asked to, through
//! `CGSSetWindowBackgroundBlurRadius`: a plain blur with no tint, as `KWin`'s
//! (ADR 0063). GPUI's `Blurred` background, an `NSVisualEffectView` with its
//! material stripped, draws no blur at all on current macOS, so the app asks
//! the window server itself. [`available`] is false there while the user
//! asks macOS to reduce transparency, and the views paint their chrome
//! opaque.

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub(crate) use linux::{Blur, available, connect, refresh};

#[cfg(target_os = "macos")]
pub(crate) use window_server::{Blur, available, connect, refresh};

/// The blur's API where the window server blurs behind a whole window.
#[cfg(target_os = "macos")]
mod window_server {
    use gpui::{App, Bounds, Corners, Global, Pixels, Window};
    use objc2_app_kit::NSWorkspace;

    use crate::appkit::native_window;

    /// How far the window server spreads what is behind a window, in points:
    /// enough that text behind the sidebar can't be read through it.
    const RADIUS: i64 = 40;

    /// What [`available`] last answered, so [`refresh`] can tell when the
    /// user switched Reduce transparency.
    #[derive(Default)]
    struct Seen(Option<bool>);

    impl Global for Seen {}

    /// Nothing to join: each window asks the window server for its own blur.
    pub(crate) const fn connect(_: &Window, _: &mut App) {}

    /// Whether what is behind a window shows through, blurred: unless the
    /// user asked macOS to reduce transparency. As [`refresh`] last saw it,
    /// so a view that asks is drawn again when the answer changes.
    pub(crate) fn available(cx: &App) -> bool {
        cx.try_global::<Seen>()
            .and_then(|seen| seen.0)
            .unwrap_or_else(blurs)
    }

    /// Whether macOS blurs now, asked of the system.
    fn blurs() -> bool {
        !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
    }

    /// Whether [`available`] changed since it was last asked here. It runs
    /// as each window draws, so it writes [`Seen`] only when the answer
    /// changed: gpui-fast draws every view that read a global again after a
    /// write, whatever was written.
    pub(crate) fn refresh(cx: &mut App) -> bool {
        let now = blurs();
        let before = cx.try_global::<Seen>().and_then(|seen| seen.0);
        if before == Some(now) {
            return false;
        }
        cx.set_global(Seen(Some(now)));
        before.is_some()
    }

    /// The blur behind one window: the whole of it, so there is no region to
    /// keep up to date.
    #[derive(Debug)]
    pub(crate) struct Blur;

    impl Blur {
        /// Asks the window server to blur behind `window`. `None` when the
        /// window isn't an AppKit one or the window server refused.
        pub(crate) fn attach(window: &Window, _: &mut App) -> Option<Self> {
            let number = native_window(window)?.windowNumber();
            match blur_behind(number) {
                0 => Some(Self),
                error => {
                    tracing::warn!(error, "the window server won't blur behind the window");
                    None
                }
            }
        }

        /// The window server blurs behind the whole window, whatever its
        /// shape: nothing to change.
        #[expect(
            clippy::unused_self,
            reason = "the same call as Linux's, whose blur keeps a region per window"
        )]
        pub(crate) const fn set(&mut self, _: Bounds<Pixels>, _: Corners<Pixels>, _: &App) {}
    }

    /// Sets the blur behind the window numbered `window`, and answers the
    /// window server's error code: 0 when it took it.
    #[expect(
        unsafe_code,
        reason = "the window server's blur has no public API; GPUI called the same function \
                  before its NSVisualEffectView, as Kitty and Ghostty do"
    )]
    fn blur_behind(window: isize) -> i32 {
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGSMainConnectionID() -> isize;
            fn CGSSetWindowBackgroundBlurRadius(
                connection: isize,
                window: isize,
                radius: i64,
            ) -> i32;
        }
        // SAFETY: both functions are exported by CoreGraphics on every macOS
        // the app supports, take plain integers, and read no memory of ours.
        unsafe { CGSSetWindowBackgroundBlurRadius(CGSMainConnectionID(), window, RADIUS) }
    }
}
