//! [`Client`]'s phase 12 requests: the control layer's confirmations and
//! status, and the control subscription, which [`Client::subscribe_control`]
//! follows as a [`ControlFeed`]: the confirmations waiting, and the focus
//! requests an agent broadcasts, and updates from Linear’s custom script.

use std::fmt;

use ensemblr_core::WorkspaceId;
use ensemblr_core::control::ConfirmationId;
use ensemblr_protocol::{
    ConciergeNotification, ControlRequest, ControlResponse, ControlStatus, ControlUpdate,
    FocusTarget, PendingConfirmation, Request, Response, Update, WorkOnIssue,
};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::{Live, reopen};

/// The opened subscription and its initial confirmations, Linear result and unread messages.
type ControlSnapshot = (
    Live,
    Vec<PendingConfirmation>,
    Option<WorkOnIssue>,
    Vec<ConciergeNotification>,
);

impl Client {
    /// Clears notification `id` after the user opens it, returning success once it is saved.
    ///
    /// # Errors
    ///
    /// Returns a connection or persistence error when the notification cannot be cleared.
    pub async fn clear_concierge_notification(&self, id: String) -> Result<(), ClientError> {
        self.done(Request::Control(
            ControlRequest::ClearConciergeNotification { id },
        ))
        .await
    }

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

    /// Follows the control layer: every confirmation waiting now, then each
    /// change, focus requests, and results from opening issues from Linear.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_control(&self) -> Result<ControlFeed, ClientError> {
        let (live, pending, work_on_issue, notifications) = open_control(self).await?;
        Ok(ControlFeed {
            client: self.clone(),
            live: Some(live),
            pending,
            work_on_issue,
            replay_notifications: !notifications.is_empty(),
            notifications,
        })
    }
}

/// What the control subscription says next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlEvent {
    /// Every unread persisted notification, on replay and after changes.
    Notifications(Vec<ConciergeNotification>),
    /// The confirmations waiting changed: all of them, oldest first.
    Confirmations(Vec<PendingConfirmation>),
    /// An agent asked the app to bring something forward.
    Focus {
        /// Its Workspace.
        workspace: WorkspaceId,
        /// What.
        target: FocusTarget,
    },
    /// Linear’s custom script opened an issue or was refused.
    WorkOnIssue(WorkOnIssue),
    /// The connection dropped; the next call subscribes again.
    Disconnected,
    /// The subscription is back after a dropped connection, with every
    /// confirmation waiting now.
    Resubscribed(Vec<PendingConfirmation>),
}

/// Follows the control layer. Dropping it ends the subscription.
pub struct ControlFeed {
    client: Client,
    live: Option<Live>,
    pending: Vec<PendingConfirmation>,
    work_on_issue: Option<WorkOnIssue>,
    notifications: Vec<ConciergeNotification>,
    replay_notifications: bool,
}

impl fmt::Debug for ControlFeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ControlFeed")
            .field("connected", &self.live.is_some())
            .field("pending", &self.pending.len())
            .finish_non_exhaustive()
    }
}

impl ControlFeed {
    /// Returns every unread notification in this feed's latest snapshot, oldest first.
    #[must_use]
    pub fn notifications(&self) -> &[ConciergeNotification] {
        &self.notifications
    }

    /// The confirmations waiting, oldest first.
    #[must_use]
    pub fn pending(&self) -> &[PendingConfirmation] {
        &self.pending
    }

    /// The next change, reconnecting like
    /// [`crate::WorkspacesSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix, such as another protocol
    /// version.
    pub async fn next(&mut self) -> Result<ControlEvent, ClientError> {
        if std::mem::take(&mut self.replay_notifications) {
            return Ok(ControlEvent::Notifications(self.notifications.clone()));
        }
        if let Some(update) = self.work_on_issue.take() {
            return Ok(ControlEvent::WorkOnIssue(update));
        }
        if let Some(live) = &mut self.live {
            while let Some(update) = live.recv().await {
                let Update::Control(update) = update else {
                    continue;
                };
                match update {
                    ControlUpdate::Notifications { notifications } => {
                        self.notifications.clone_from(&notifications);
                        return Ok(ControlEvent::Notifications(notifications));
                    }
                    ControlUpdate::ConfirmationPending { confirmation } => {
                        self.pending.retain(|held| held.id != confirmation.id);
                        self.pending.push(confirmation);
                    }
                    ControlUpdate::ConfirmationResolved { confirmation } => {
                        let before = self.pending.len();
                        self.pending.retain(|held| held.id != confirmation);
                        if self.pending.len() == before {
                            continue;
                        }
                    }
                    ControlUpdate::Focus { workspace, target } => {
                        return Ok(ControlEvent::Focus { workspace, target });
                    }
                    ControlUpdate::WorkOnIssue { update } => {
                        return Ok(ControlEvent::WorkOnIssue(update));
                    }
                }
                return Ok(ControlEvent::Confirmations(self.pending.clone()));
            }
            self.live = None;
            return Ok(ControlEvent::Disconnected);
        }
        let (live, pending, work_on_issue, notifications) =
            reopen(|| open_control(&self.client)).await?;
        self.live = Some(live);
        self.pending.clone_from(&pending);
        self.work_on_issue = work_on_issue;
        self.notifications = notifications;
        self.replay_notifications = true;
        Ok(ControlEvent::Resubscribed(pending))
    }
}

/// Subscribes through `client` and returns the live feed, waiting confirmations,
/// any held Linear update and unread notifications, or a connection/daemon error.
async fn open_control(client: &Client) -> Result<ControlSnapshot, ClientError> {
    let (live, (pending, work_on_issue, notifications)) = client
        .open_subscription(
            Request::Control(ControlRequest::Subscribe),
            |response| match response {
                Response::Control(ControlResponse::Subscribed {
                    pending,
                    work_on_issue,
                    notifications,
                }) => Some((pending, work_on_issue, notifications)),
                _ => None,
            },
        )
        .await?;
    Ok((live, pending, work_on_issue, notifications))
}
