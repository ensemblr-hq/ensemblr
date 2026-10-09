//! Filing a Task: its title, pinning it and the Project it is in.

use concierge_core::{ProjectId, TaskId};
use concierge_protocol::Request;

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Gives `task` the title the user chose. A title Claude Code is still
    /// making for it no longer replaces it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the title is blank or longer than 200 characters.
    pub async fn rename_task(&self, task: TaskId, title: String) -> Result<(), ClientError> {
        self.done(Request::RenameTask { task, title }).await
    }

    /// Pins `task`, or moves it among the pinned Tasks, so it sits just
    /// above `before`, or below every pinned Task when `before` is `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn pin_task(&self, task: TaskId, before: Option<TaskId>) -> Result<(), ClientError> {
        self.done(Request::PinTask { task, before }).await
    }

    /// Unpins `task`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn unpin_task(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::UnpinTask { task }).await
    }

    /// Moves `task` into `project`, or out of its Project with `None`. Its
    /// `claude` stops and resumes the same conversation in the new place
    /// with the next message.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because it doesn't know the Project.
    pub async fn move_task(
        &self,
        task: TaskId,
        project: Option<ProjectId>,
    ) -> Result<(), ClientError> {
        self.done(Request::MoveTask { task, project }).await
    }
}
