//! Blur behind a window's translucent parts, where the desktop offers it.
//!
//! On Linux the compositor blurs, through ext-background-effect-v1, and only
//! behind the shape the app asks for. On macOS every window asks GPUI for its
//! `Blurred` background: an `NSVisualEffectView` behind the whole window with
//! its tint and its extra saturation taken out, so it blurs as plainly as
//! `KWin` does (ADR 0063). AppKit clips it to the window's shape, so there is
//! no region to set, and the overlays round their windows to their cards.
//! [`available`] is false there only while the user asks macOS to reduce
//! transparency, when the effect view turns opaque.

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub(crate) use linux::{Blur, available, connect, refresh};

#[cfg(target_os = "macos")]
pub(crate) use appkit::{Blur, available, connect, refresh};

/// The blur's API where AppKit blurs every window whole.
#[cfg(target_os = "macos")]
mod appkit {
    use gpui::{App, Bounds, Corners, Global, Pixels, Window};
    use objc2_app_kit::NSWorkspace;

    /// What [`available`] last answered, so [`refresh`] can tell when the
    /// user switched Reduce transparency.
    #[derive(Default)]
    struct Seen(Option<bool>);

    impl Global for Seen {}

    /// Nothing to join: GPUI asks AppKit for the blur.
    pub(crate) const fn connect(_: &Window, _: &mut App) {}

    /// Whether what is behind a window shows through, blurred: unless the
    /// user asked macOS to reduce transparency.
    pub(crate) fn available(_: &App) -> bool {
        !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
    }

    /// Whether [`available`] changed since it was last asked here.
    pub(crate) fn refresh(cx: &mut App) -> bool {
        let now = available(cx);
        let seen = cx.default_global::<Seen>();
        let changed = seen.0.is_some_and(|before| before != now);
        seen.0 = Some(now);
        changed
    }

    /// A blur region no window needs: AppKit blurs each window whole.
    pub(crate) enum Blur {}

    impl Blur {
        /// No window needs one.
        pub(crate) const fn attach(_: &Window, _: &mut App) -> Option<Self> {
            None
        }

        /// There is none to change.
        pub(crate) const fn set(&mut self, _: Bounds<Pixels>, _: Corners<Pixels>, _: &App) {
            match *self {}
        }
    }
}
