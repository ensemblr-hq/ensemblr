//! Blur behind a window's translucent parts, where the desktop offers it.
//!
//! Only Linux blurs, through the compositor's ext-background-effect-v1. On
//! macOS the app's windows are opaque: no blur and no vibrancy (ADR 0063), so
//! [`available`] is false there and the views paint their chrome opaque.

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub(crate) use linux::{Blur, available, connect, refresh};

#[cfg(target_os = "macos")]
pub(crate) use opaque::{Blur, available, connect, refresh};

/// The blur's API where nothing blurs: every window is opaque.
#[cfg(target_os = "macos")]
mod opaque {
    use gpui::{App, Bounds, Corners, Pixels, Window};

    /// Nothing to join where nothing blurs.
    pub(crate) const fn connect(_: &Window, _: &mut App) {}

    /// Nothing blurs behind the app's windows.
    pub(crate) const fn available(_: &App) -> bool {
        false
    }

    /// Nothing changes.
    pub(crate) const fn refresh(_: &mut App) -> bool {
        false
    }

    /// A blur no window has.
    pub(crate) enum Blur {}

    impl Blur {
        /// No window has one.
        pub(crate) const fn attach(_: &Window, _: &mut App) -> Option<Self> {
            None
        }

        /// There is none to change.
        pub(crate) const fn set(&mut self, _: Bounds<Pixels>, _: Corners<Pixels>, _: &App) {
            match *self {}
        }
    }
}
