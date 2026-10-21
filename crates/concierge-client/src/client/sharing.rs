//! Sharing a Task with Collaborators (ADR 0066, 0086).

use concierge_core::{AccountId, TaskId};
use concierge_protocol::Request;

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Invites the Account with the email address `email`, on this
    /// Machine's Sync server, into `task` as a Collaborator.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: this
    /// Machine isn't signed in, the server can't be reached or has no
    /// Account with that address, the address is this Account's own, the
    /// Task is in a Project, or another Account started it.
    pub async fn invite_collaborator(
        &self,
        task: TaskId,
        email: String,
    ) -> Result<(), ClientError> {
        self.done(Request::InviteCollaborator { task, email }).await
    }

    /// Removes the Collaborator `account` from `task`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because another Account started the Task.
    pub async fn remove_collaborator(
        &self,
        task: TaskId,
        account: AccountId,
    ) -> Result<(), ClientError> {
        self.done(Request::RemoveCollaborator { task, account })
            .await
    }

    /// Says whether the user is typing in `task`, for the other Accounts
    /// that share it. Send `true` at most every few seconds while the text
    /// changes, and `false` once the composer is empty or the message went.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn set_typing(&self, task: TaskId, typing: bool) -> Result<(), ClientError> {
        self.done(Request::SetTyping { task, typing }).await
    }
}
