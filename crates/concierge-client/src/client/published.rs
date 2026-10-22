//! Published copies of a Task, and removing a deleted Task from the Sync
//! server for good (ADR 0079, 0095).

use concierge_core::TaskId;
use concierge_protocol::{PublishedCopy, Request, Response};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Publishes `task` as a new Published copy and returns the Task's
    /// copies afterwards, the new one first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: this
    /// Machine isn't signed in, the server can't be reached or turns
    /// publishing off, or the copy is too large.
    pub async fn publish(&self, task: TaskId) -> Result<Vec<PublishedCopy>, ClientError> {
        self.copies(Request::Publish { task }).await
    }

    /// This Account's Published copies of `task`, newest first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or the server
    /// can't be asked.
    pub async fn published_copies(&self, task: TaskId) -> Result<Vec<PublishedCopy>, ClientError> {
        self.copies(Request::PublishedCopies { task }).await
    }

    /// Unpublishes the copy `id` of `task` and returns the copies left.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn unpublish(
        &self,
        task: TaskId,
        id: String,
    ) -> Result<Vec<PublishedCopy>, ClientError> {
        self.copies(Request::Unpublish { task, id }).await
    }

    /// Removes the deleted Task `task` from the Sync server for good.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: the
    /// Task isn't deleted, this Machine isn't signed in, the server can't
    /// be reached, or another Account started the Task.
    pub async fn remove_from_server(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::RemoveFromServer { task }).await
    }

    async fn copies(&self, request: Request) -> Result<Vec<PublishedCopy>, ClientError> {
        match self.request(request).await? {
            Response::PublishedCopies { copies } => Ok(copies),
            _ => Err(ClientError::Unexpected),
        }
    }
}
