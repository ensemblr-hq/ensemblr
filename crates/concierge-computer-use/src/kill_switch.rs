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
    /// The keys, as the desktop describes the shortcut it bound.
    trigger: Option<String>,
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
            trigger: None,
            _binding: Box::new(binding),
        }
    }

    /// This, saying the hotkey is `trigger`, as the desktop describes it.
    #[must_use]
    pub fn with_trigger(self, trigger: impl Into<String>) -> Self {
        Self {
            trigger: Some(trigger.into()),
            ..self
        }
    }

    /// The keys that fire it, as the desktop describes them, if known.
    #[must_use]
    pub fn trigger(&self) -> Option<&str> {
        self.trigger.as_deref()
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
