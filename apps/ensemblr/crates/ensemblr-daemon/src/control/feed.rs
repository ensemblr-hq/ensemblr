//! The control subscription (Builder B): the confirmations waiting and
//! the focus requests `open_tab` and the focus ops broadcast, to every
//! connected app, and the user's answers.

use std::sync::Arc;

use ensemblr_core::control::ConfirmationId;
use ensemblr_protocol::{ControlFailure, ControlResponse, Failure, RequestId, Response};

use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// `ControlRequest::Subscribe` → `Control(Subscribed)`. Step 0: nothing
/// waits, and nothing is sent after.
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let _ = (shared, subscriber);
    Response::Control(ControlResponse::Subscribed {
        pending: Vec::new(),
    })
}

/// Ends a control subscription. Whether `subscription` was one.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let _ = (shared, connection, subscription);
    false
}

/// `connection` has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    let _ = (shared, connection);
}

/// `ControlRequest::AnswerConfirmation` → `Done`.
///
/// # Errors
///
/// `unknown_confirmation` when none such waits.
pub(crate) fn answer(
    shared: &Arc<Shared>,
    confirmation: ConfirmationId,
    approve: bool,
) -> Result<Response, Failure> {
    let _ = (shared, approve);
    Err(Failure::Control(ControlFailure::UnknownConfirmation {
        confirmation,
    }))
}
