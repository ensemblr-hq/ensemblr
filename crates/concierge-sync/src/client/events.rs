//! The replicated log's requests (ADR 0073).

use super::{EVENTS_LIMIT, Method, SyncClient, SyncError, encode};
use crate::wire::{
    EVENTS_PATH, EventBatch, EventsStored, MachineToken, PULL_PATH, PullRequest, Pulled,
};

impl SyncClient {
    /// Pushes `batch`, the Machine's own events from where the server's
    /// copy ends. The server holds all of it or none.
    ///
    /// # Errors
    ///
    /// A [`SyncError`], after [`EVENTS_TIMEOUT`](super::EVENTS_TIMEOUT) at most. A refusal's [`kind`](SyncError::kind) says why:
    /// [`ClockAhead`](crate::wire::ErrorKind::ClockAhead) when an event is
    /// stamped too far ahead of the server's clock,
    /// [`EventGap`](crate::wire::ErrorKind::EventGap) when events before the
    /// batch are missing (the message says where to start), and
    /// [`EventConflict`](crate::wire::ErrorKind::EventConflict) when the
    /// server holds other events under the same ids.
    pub async fn push_events(
        &self,
        token: &MachineToken,
        batch: &EventBatch,
    ) -> Result<EventsStored, SyncError> {
        self.json_within(
            EVENTS_LIMIT,
            Method::Post,
            EVENTS_PATH,
            Some(token),
            Some(encode(batch)),
        )
        .await
    }

    /// Asks for the events of the Account's other Machines that `request`
    /// says this Machine lacks. [`Pulled::more`] says to ask again.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn pull(
        &self,
        token: &MachineToken,
        request: &PullRequest,
    ) -> Result<Pulled, SyncError> {
        self.json_within(
            EVENTS_LIMIT,
            Method::Post,
            PULL_PATH,
            Some(token),
            Some(encode(request)),
        )
        .await
    }
}
