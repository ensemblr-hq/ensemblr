//! [`Client`]'s Session requests (phase 5): open one, send it a message,
//! stop its turn, follow it, and read the daemon's counters.

use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{DaemonMetrics, Request, Response, SessionSummary, SessionView};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::{Live, SessionSubscription};

impl Client {
    /// Opens a Session in a live Workspace on the Harness `model` names
    /// (`fake/mix-a`), and sends it `prompt`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn start_session(
        &self,
        workspace: WorkspaceId,
        model: impl Into<String>,
        prompt: impl Into<String>,
    ) -> Result<SessionSummary, ClientError> {
        let request = Request::StartSession {
            workspace,
            model: model.into(),
            prompt: prompt.into(),
        };
        match self.request(request).await? {
            Response::SessionStarted { summary } => Ok(summary),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends a Session a message: it starts a turn, or waits for the one
    /// that runs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn send_message(
        &self,
        session: SessionId,
        text: impl Into<String>,
    ) -> Result<(), ClientError> {
        let request = Request::SendMessage {
            session,
            text: text.into(),
        };
        self.done(request).await
    }

    /// Stops the turn a Session runs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn interrupt_session(&self, session: SessionId) -> Result<(), ClientError> {
        self.done(Request::InterruptSession { session }).await
    }

    /// The daemon's counters since it started.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn metrics(&self) -> Result<DaemonMetrics, ClientError> {
        match self.request(Request::Metrics).await? {
            Response::Metrics { metrics } => Ok(metrics),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Follows one Session in full: its changes, at most one frame of them
    /// at a time, or a resync when this client fell behind.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_session(
        &self,
        session: SessionId,
    ) -> Result<SessionSubscription, ClientError> {
        let (live, view) = self.open_session_subscription(session).await?;
        Ok(SessionSubscription::new(self.clone(), session, live, view))
    }

    /// Opens a Session subscription on the current connection.
    pub(crate) async fn open_session_subscription(
        &self,
        session: SessionId,
    ) -> Result<(Live, Box<SessionView>), ClientError> {
        self.open_subscription(
            Request::SubscribeSession { session },
            |response| match response {
                Response::SessionSubscribed { view } => Some(view),
                _ => None,
            },
        )
        .await
    }
}
