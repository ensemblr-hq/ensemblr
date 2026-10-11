//! Filing a Task: its title, pinning it, its place in its list, the
//! Project it is in, and deleting it.

use std::path::PathBuf;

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

    /// Puts `task` just above `next_to`, or just below it with `below`,
    /// among the unpinned Tasks of `next_to`'s list. On the way it's
    /// unpinned and moves into `next_to`'s Project, or out of its own, as
    /// [`Client::move_task`] would.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because `next_to` is pinned.
    pub async fn place_task(
        &self,
        task: TaskId,
        next_to: TaskId,
        below: bool,
    ) -> Result<(), ClientError> {
        self.done(Request::PlaceTask {
            task,
            next_to,
            below,
        })
        .await
    }

    /// Deletes `task`, stopping its `claude`. It leaves the Task list and
    /// search; its Scratch and its Claude Code session go to the trash.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn delete_task(&self, task: TaskId) -> Result<(), ClientError> {
        self.delete_task_trashing(task, Vec::new()).await
    }

    /// [`Client::delete_task`], moving the files in `trash` to the trash as
    /// well: files the Task created outside its Scratch that the user picked
    /// one by one (ADR 0050). Any other path, a file it only changed
    /// included, stays where it is.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn delete_task_trashing(
        &self,
        task: TaskId,
        trash: Vec<PathBuf>,
    ) -> Result<(), ClientError> {
        self.done(Request::DeleteTask { task, trash }).await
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
