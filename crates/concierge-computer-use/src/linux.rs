//! The Linux backend: the xdg-desktop-portal `ScreenCast` and `RemoteDesktop`
//! portals for the screen and input, and the `GlobalShortcuts` portal for
//! the kill switch (ADR 0022).
//!
//! A placeholder until phase 10's third step fills it in with `ashpd` and
//! `PipeWire`. Until then both refuse, so Computer use fails closed.

use crate::backend::{Backend, BackendError, BackendSession, BoxFuture};
use crate::kill_switch::{Armed, KillSwitch, KillSwitchError};

/// What both placeholders say.
const NOT_YET: &str = "Computer use isn't available yet: the desktop portal backend isn't built.";

/// The portal backend.
#[derive(Debug, Clone, Default)]
pub struct PortalBackend {}

impl PortalBackend {
    /// The backend for this desktop session.
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }
}

impl Backend for PortalBackend {
    fn start_session(&self) -> BoxFuture<'_, Result<Box<dyn BackendSession>, BackendError>> {
        Box::pin(async { Err(BackendError::Unavailable(NOT_YET.to_owned())) })
    }
}

/// The kill switch over the `GlobalShortcuts` portal.
#[derive(Debug, Clone, Default)]
pub struct PortalKillSwitch {}

impl PortalKillSwitch {
    /// The kill switch for this desktop session.
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }
}

impl KillSwitch for PortalKillSwitch {
    fn arm(&self) -> BoxFuture<'_, Result<Armed, KillSwitchError>> {
        Box::pin(async { Err(KillSwitchError(NOT_YET.to_owned())) })
    }
}
