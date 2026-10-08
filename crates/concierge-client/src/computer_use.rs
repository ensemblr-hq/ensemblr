//! Computer use as an overlay host drives it (ADR 0022).

use concierge_core::TaskId;
use concierge_protocol::{ComputerUseState, Request, Response};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::{ComputerUseSubscription, Live};

impl Client {
    /// Registers this client as an overlay host for Computer use: it gets
    /// every consent question and overlay change until the subscription is
    /// dropped. Computer use refuses to start while no host is registered.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_computer_use(&self) -> Result<ComputerUseSubscription, ClientError> {
        let (live, state) = self.open_computer_use_subscription().await?;
        Ok(ComputerUseSubscription::new(self.clone(), live, state))
    }

    /// Answers the consent question `request` of `task`: whether the user
    /// lets it use Computer use for the rest of its turn.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the question has closed.
    pub async fn answer_computer_use_consent(
        &self,
        task: TaskId,
        request: impl Into<String>,
        allow: bool,
    ) -> Result<(), ClientError> {
        self.done(Request::AnswerComputerUseConsent {
            task,
            request: request.into(),
            allow,
        })
        .await
    }

    /// Tells the daemon `task`'s overlay is on screen, so its session can
    /// start.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn overlay_shown(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::OverlayShown { task }).await
    }

    /// Stops `task`'s Computer use session for the rest of its turn.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn stop_computer_use(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::StopComputerUse { task }).await
    }

    pub(crate) async fn open_computer_use_subscription(
        &self,
    ) -> Result<(Live, ComputerUseState), ClientError> {
        let connection = self.connection().await?;
        let (id, response, updates) = connection.subscribe(Request::SubscribeComputerUse).await?;
        let live = Live::new(connection, id, updates);
        match response {
            Response::ComputerUseSubscribed { state } => Ok((live, state)),
            _ => Err(ClientError::Unexpected),
        }
    }
}
