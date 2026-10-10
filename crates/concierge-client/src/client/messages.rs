//! Talking to a Task: messages, the model and thinking level, files to
//! mention, permission
//! and Question answers and the archive.

use std::path::PathBuf;

use concierge_core::{ApprovalMode, TaskId, ThinkingLevel};
use concierge_protocol::{FileMatch, PermissionAnswer, QuestionAnswer, Request, Response};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Sends the user's next message to `task`, with `attachments`: files
    /// by absolute path, which the daemon copies into the Task's Scratch
    /// for Claude to read. Returns once the message is in the Task's
    /// history; what Claude makes of it arrives through a subscription.
    /// The text can be empty when there are attachments.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Task is archived, or an attachment isn't a
    /// readable file, is over 50 MB, or is one more than 20. Then nothing
    /// is sent.
    pub async fn send_message(
        &self,
        task: TaskId,
        text: impl Into<String>,
        attachments: Vec<PathBuf>,
    ) -> Result<(), ClientError> {
        self.done(Request::SendMessage {
            task,
            text: text.into(),
            attachments,
        })
        .await
    }

    /// Picks the model `task` runs on from its next turn: a
    /// [`ModelOption::value`](crate::ModelOption::value) from
    /// [`TaskState::options`](crate::TaskState::options), or `None` (or
    /// `default`) for Claude Code's own pick. Only this Task changes.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the name can't be a model.
    pub async fn set_model(&self, task: TaskId, model: Option<String>) -> Result<(), ClientError> {
        self.done(Request::SetModel { task, model }).await
    }

    /// Picks the thinking level `task` runs at from its next turn, or
    /// `None` for Claude Code's default. Only this Task changes. Its
    /// `claude` gets the closest level its model offers, by the model's
    /// [`ModelOption::thinking_levels`](crate::ModelOption::thinking_levels).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_thinking_level(
        &self,
        task: TaskId,
        level: Option<ThinkingLevel>,
    ) -> Result<(), ClientError> {
        self.done(Request::SetThinkingLevel { task, level }).await
    }

    /// The files `task` reaches whose path matches `query`, what the user
    /// typed after "@", best first: at most `limit` of them, which the
    /// daemon caps. An empty query lists the Task's Outputs, newest first,
    /// then what is near the top of the places it reaches. Insert a
    /// match's [`FileMatch::mention`](crate::FileMatch::mention) after the
    /// "@".
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn find_files(
        &self,
        task: TaskId,
        query: impl Into<String>,
        limit: u32,
    ) -> Result<Vec<FileMatch>, ClientError> {
        let request = Request::FindFiles {
            task,
            query: query.into(),
            limit,
        };
        match self.request(request).await? {
            Response::Files { files } => Ok(files),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Stops the turn `task` is working on.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn interrupt(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::Interrupt { task }).await
    }

    /// Answers one of `task`'s permission requests.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the request was already answered.
    pub async fn answer_permission(
        &self,
        task: TaskId,
        request: impl Into<String>,
        answer: PermissionAnswer,
    ) -> Result<(), ClientError> {
        self.done(Request::AnswerPermission {
            task,
            request: request.into(),
            answer,
        })
        .await
    }

    /// Answers, or declines, Questions `task`'s Claude asked.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: the
    /// Questions were already answered or withdrawn, or a reply doesn't fit
    /// its Question, such as a label Claude didn't offer.
    pub async fn answer_question(
        &self,
        task: TaskId,
        request: impl Into<String>,
        answer: QuestionAnswer,
    ) -> Result<(), ClientError> {
        self.done(Request::AnswerQuestion {
            task,
            request: request.into(),
            answer,
        })
        .await
    }

    /// Changes `task`'s Approval mode.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_approval_mode(
        &self,
        task: TaskId,
        approval_mode: ApprovalMode,
    ) -> Result<(), ClientError> {
        self.done(Request::SetApprovalMode {
            task,
            approval_mode,
        })
        .await
    }

    /// Archives `task`, stopping its `claude` if it runs.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn archive(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::Archive { task }).await
    }

    /// Brings `task` back from the archive.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn unarchive(&self, task: TaskId) -> Result<(), ClientError> {
        self.done(Request::Unarchive { task }).await
    }
}
