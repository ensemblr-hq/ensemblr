//! Exclusive ownership of an empty tab until its first message is accepted.

use ensemblr_control::Envelope;
use ensemblr_core::SessionId;

use super::super::scope::denied;
use crate::shared::Shared;
use crate::state::lock;

/// A control start's claim, released on completion, failure or cancellation.
pub(super) struct Claim<'a> {
    shared: &'a Shared,
    session: SessionId,
}

impl<'a> Claim<'a> {
    /// Claims `session` in `shared`, returning a guard without holding the mutex.
    ///
    /// # Errors
    /// Refuses a competing start immediately, before it can change the tab.
    pub(super) fn take(shared: &'a Shared, session: SessionId) -> Result<Self, Envelope> {
        if !lock(&shared.control.conversations.inner)
            .starting
            .insert(session)
        {
            return Err(denied(format!(
                "`{session}` is already being started. Leave out `chatTabId` to open a new one."
            )));
        }
        Ok(Self { shared, session })
    }
}

impl Drop for Claim<'_> {
    /// Releases this guard's Session so an unused tab can be tried again.
    fn drop(&mut self) {
        lock(&self.shared.control.conversations.inner)
            .starting
            .remove(&self.session);
    }
}
