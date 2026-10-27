//! The macOS backend: `ScreenCaptureKit` for the screen, `CGEvent` for
//! input, and an event tap for the kill switch (ADR 0008, ADR 0069).
//!
//! - [`MacBackend`] starts each session on the main display, the one with
//!   the menu bar. Screenshots come from `SCScreenshotManager` (`capture`);
//!   input goes in as `CGEvent`s posted where the hardware's own enter
//!   (`input`). Unlike a Linux compositor, macOS shows no dialog per
//!   session: it asks once, for two permissions.
//! - [`EventTapKillSwitch`] watches key presses through an event tap on a
//!   thread of its own, for Control-Option-Shift-Escape, which it swallows
//!   (`shortcut`).
//! - Both need the daemon to hold Accessibility, and screenshots need
//!   Screen & System Audio Recording (`permission`). A session that lacks
//!   either has macOS ask for it and fails, saying where to turn it on.
//!
//! The daemon is the program that holds the permissions: it captures and
//! injects, as it holds the portal session on Linux (ADR 0022). System
//! Settings lists it as `concierge-daemon`.

mod capture;
mod input;
mod permission;
mod session;
mod shortcut;

use crate::backend::{Backend, BackendError, BackendSession, BoxFuture};
use crate::kill_switch::{Armed, KillSwitch, KillSwitchError};

/// The `ScreenCaptureKit` and `CGEvent` backend.
#[derive(Debug, Clone, Default)]
pub struct MacBackend {}

impl MacBackend {
    /// The backend for this login session. It touches nothing until a
    /// session starts.
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }
}

impl Backend for MacBackend {
    /// Always available. The permissions it needs are asked for when a
    /// session first lacks them: macOS can't tell a permission never asked
    /// for from one the user turned off, and a Grant reported unavailable
    /// couldn't be turned on to ask.
    fn availability(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async { Ok(()) })
    }

    fn start_session(&self) -> BoxFuture<'_, Result<Box<dyn BackendSession>, BackendError>> {
        Box::pin(async {
            let session: Box<dyn BackendSession> = Box::new(session::start()?);
            Ok(session)
        })
    }
}

/// The kill switch, an event tap that watches for its keys.
#[derive(Debug, Clone, Default)]
pub struct EventTapKillSwitch {}

impl EventTapKillSwitch {
    /// The kill switch for this login session.
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }
}

impl KillSwitch for EventTapKillSwitch {
    fn arm(&self) -> BoxFuture<'_, Result<Armed, KillSwitchError>> {
        Box::pin(shortcut::arm())
    }
}
