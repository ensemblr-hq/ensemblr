//! [`Client`]'s phase 12 requests: the control layer's confirmations and
//! status. Builder B adds the control subscription's feed here (the
//! confirmations waiting and the focus requests an agent broadcasts).

use ensemblr_core::control::ConfirmationId;
use ensemblr_protocol::{ControlRequest, ControlResponse, ControlStatus, Request, Response};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// Answers a confirmation an agent's call waits on.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as with `control` `unknown_confirmation`.
    pub async fn answer_confirmation(
        &self,
        confirmation: ConfirmationId,
        approve: bool,
    ) -> Result<(), ClientError> {
        self.done(Request::Control(ControlRequest::AnswerConfirmation {
            confirmation,
            approve,
        }))
        .await
    }

    /// Where the control server stands.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn control_status(&self) -> Result<ControlStatus, ClientError> {
        match self
            .request(Request::Control(ControlRequest::Status))
            .await?
        {
            Response::Control(ControlResponse::Status { status }) => Ok(status),
            _ => Err(ClientError::Unexpected),
        }
    }
}
