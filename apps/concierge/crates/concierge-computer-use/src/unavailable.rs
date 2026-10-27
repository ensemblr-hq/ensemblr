//! A backend and a kill switch for where Computer use can't work, which
//! refuse with the reason.

use crate::backend::{Backend, BackendError, BackendSession, BoxFuture};
use crate::kill_switch::{Armed, KillSwitch, KillSwitchError};

/// A backend that starts no session and says why.
#[derive(Debug, Clone)]
pub struct UnavailableBackend {
    reason: String,
}

impl UnavailableBackend {
    /// A backend that refuses every session with `reason`.
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl Backend for UnavailableBackend {
    fn availability(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move { Err(self.reason.clone()) })
    }

    fn start_session(&self) -> BoxFuture<'_, Result<Box<dyn BackendSession>, BackendError>> {
        Box::pin(async move { Err(BackendError::Unavailable(self.reason.clone())) })
    }
}

/// A kill switch that never arms, and says why. Computer use fails closed
/// on it.
#[derive(Debug, Clone)]
pub struct UnavailableKillSwitch {
    reason: String,
}

impl UnavailableKillSwitch {
    /// A kill switch that refuses to arm with `reason`.
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl KillSwitch for UnavailableKillSwitch {
    fn arm(&self) -> BoxFuture<'_, Result<Armed, KillSwitchError>> {
        Box::pin(async move { Err(KillSwitchError(self.reason.clone())) })
    }
}
