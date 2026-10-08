//! The kill switch: a hotkey the daemon binds for the length of a session,
//! which ends it whatever Claude is doing (ADR 0022).

use std::any::Any;
use std::fmt;

use tokio::sync::oneshot;

use crate::backend::BoxFuture;

/// Why the kill switch couldn't be bound. Computer use then doesn't start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct KillSwitchError(pub String);

/// Binds the kill switch. On Linux, phase 10's third step binds it through the
/// `GlobalShortcuts` portal.
pub trait KillSwitch: Send + Sync + fmt::Debug {
    /// Binds the hotkey until the returned [`Armed`] is dropped.
    fn arm(&self) -> BoxFuture<'_, Result<Armed, KillSwitchError>>;
}

/// A bound kill switch. Dropping it unbinds the hotkey.
pub struct Armed {
    fired: oneshot::Receiver<()>,
    /// Whatever keeps the hotkey bound, such as a portal session.
    _binding: Box<dyn Any + Send>,
}

impl Armed {
    /// A kill switch that fires when `fired` gets a value, and stays bound
    /// while `binding` lives.
    #[must_use]
    pub fn new(fired: oneshot::Receiver<()>, binding: impl Any + Send) -> Self {
        Self {
            fired,
            _binding: Box::new(binding),
        }
    }

    /// Waits until the hotkey fires, and returns `true`. Returns `false`
    /// when the binding is lost without firing, such as when the portal
    /// session ends: the hotkey can no longer stop anything, so the caller
    /// stops the session too. Cancel safe.
    pub async fn fired(&mut self) -> bool {
        (&mut self.fired).await.is_ok()
    }
}

impl fmt::Debug for Armed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Armed").finish_non_exhaustive()
    }
}
