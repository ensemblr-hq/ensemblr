//! Local update status and restart controls.

use concierge_protocol::{Request, Response, UpdateRequest};

use crate::subscription::reopen;
use crate::{Client, ClientError};

pub use concierge_protocol::{
    PackageManager, UpdateBlocked, UpdatePolicy, UpdateProgress, UpdateRestart, UpdateSnapshot,
    UpdateState,
};

/// A local update feed that reconnects and returns a new snapshot after a daemon restart.
#[derive(Debug)]
pub struct UpdateFeed {
    client: Client,
    snapshot: UpdateSnapshot,
}

impl UpdateFeed {
    /// Returns the most recent snapshot, including the initial answer.
    #[must_use]
    pub const fn snapshot(&self) -> &UpdateSnapshot {
        &self.snapshot
    }

    /// Waits for a replacement snapshot or a fresh snapshot after reconnecting.
    ///
    /// # Errors
    ///
    /// The daemon refused the request or speaks an incompatible protocol.
    pub async fn next(&mut self) -> Result<UpdateSnapshot, ClientError> {
        loop {
            let current = match self.client.watch_update(Some(&self.snapshot)).await {
                Ok(current) if current == self.snapshot => continue,
                Ok(current) => current,
                Err(error) if !self.client.updates_pinned() && error.is_transient() => {
                    reopen(|| self.client.watch_update(None)).await?
                }
                Err(error) => return Err(error),
            };
            self.snapshot = current.clone();
            return Ok(current);
        }
    }
}

impl Client {
    /// Opens the update feed and returns the daemon's current snapshot.
    ///
    /// # Errors
    ///
    /// The daemon could not be reached or refused the request.
    pub async fn subscribe_updates(&self) -> Result<UpdateFeed, ClientError> {
        let snapshot = self.watch_update(None).await?;
        Ok(UpdateFeed {
            client: self.clone(),
            snapshot,
        })
    }

    /// Installs `version` when at most `approved` work items would be interrupted.
    ///
    /// # Errors
    ///
    /// The daemon could not be reached, the request could not be queued,
    /// or the reply was lost or contained a refusal.
    pub async fn restart_update(
        &self,
        version: String,
        approved: u32,
    ) -> Result<UpdateRestart, ClientError> {
        let request = Request::Updates(UpdateRequest::Restart { version, approved });
        match self.connection().await?.request_restart(request).await? {
            Response::UpdateRestart(disposition) => Ok(disposition),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Records `version` for installation at the next daemon start, if idle.
    ///
    /// # Errors
    ///
    /// The daemon could not be reached or refused the request.
    pub async fn defer_update(&self, version: String) -> Result<UpdateRestart, ClientError> {
        self.update_disposition(UpdateRequest::Defer { version })
            .await
    }

    /// Saves the local preference and applies it immediately.
    ///
    /// # Errors
    ///
    /// The daemon refused the request or could not save the preference.
    pub async fn set_automatic_updates(&self, enabled: bool) -> Result<(), ClientError> {
        match self
            .request(Request::Updates(UpdateRequest::SetAutomatic { enabled }))
            .await?
        {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the daemon to check for updates now and returns the snapshot the
    /// check left.
    ///
    /// # Errors
    ///
    /// The daemon could not be reached or refused the request.
    pub async fn check_updates(&self) -> Result<UpdateSnapshot, ClientError> {
        match self.request(Request::Updates(UpdateRequest::Check)).await? {
            Response::UpdateSnapshot(snapshot) => Ok(snapshot),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Returns the current snapshot or waits for it to differ from `after`.
    async fn watch_update(
        &self,
        after: Option<&UpdateSnapshot>,
    ) -> Result<UpdateSnapshot, ClientError> {
        let request = UpdateRequest::Watch {
            after: after.cloned().map(Box::new),
        };
        match self.request(Request::Updates(request)).await? {
            Response::UpdateSnapshot(snapshot) => Ok(snapshot),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends an install operation and returns its disposition.
    async fn update_disposition(
        &self,
        request: UpdateRequest,
    ) -> Result<UpdateRestart, ClientError> {
        match self.request(Request::Updates(request)).await? {
            Response::UpdateRestart(disposition) => Ok(disposition),
            _ => Err(ClientError::Unexpected),
        }
    }
}
