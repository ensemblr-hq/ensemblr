//! The daemon without its socket, for the integration tests in this
//! crate's `tests/`. Nothing else uses it: clients go through the socket.

use std::sync::Arc;

use ensemblr_protocol::{Failure, Request, Response};

use crate::config::Config;
use crate::ops;
use crate::shared::{Shared, StartError};

/// The daemon's state and its answers, in this process.
#[derive(Debug)]
pub struct InProcess {
    shared: Arc<Shared>,
}

impl InProcess {
    /// Opens the daemon's state on `config`, as [`crate::Daemon::start`]
    /// does, without listening. Call it inside a tokio runtime.
    ///
    /// # Errors
    ///
    /// As [`crate::Daemon::start`], less the socket's.
    pub fn open(config: Config) -> Result<Self, StartError> {
        Ok(Self {
            shared: Shared::open(config)?,
        })
    }

    /// Answers `request` as a connection would. `Status`, `Stop` and
    /// subscriptions are the server's, so they get
    /// [`Failure::Unsupported`] here.
    ///
    /// # Errors
    ///
    /// The request's [`Failure`].
    pub async fn request(&self, request: Request) -> Result<Response, Failure> {
        ops::answer(&self.shared, request).await
    }

    /// Returns the activity in the Session feed for `session`, if open.
    #[must_use]
    pub fn session_activity(
        &self,
        session: ensemblr_core::SessionId,
    ) -> Option<ensemblr_protocol::SessionActivity> {
        self.shared
            .live
            .hub
            .session(session)
            .map(|feed| feed.detail().activity)
    }

    /// Stops what the daemon started.
    pub fn close(self) {
        self.shared.close();
    }
}
