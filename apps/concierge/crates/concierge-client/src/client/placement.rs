//! Where things live: picking a new Task's Account, moving a thing to
//! another Account, and what a message takes from one (ADR 0097).

use std::path::PathBuf;

use concierge_core::{AccountChoice, TaskId};
use concierge_protocol::{
    AccountMove, AccountThing, NewTask, ReachWarning, Request, Response, TaskInfo,
};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Starts a new Task with what `new` names; `NewTask::default()` is a
    /// plain Chat in the Default Account.
    ///
    /// # Errors
    ///
    /// As [`Client::create_task_holding`], and an Account the Machine isn't
    /// signed in to, or one other than a Project's for a Task in it.
    pub async fn create_task_from(&self, new: NewTask) -> Result<TaskInfo, ClientError> {
        match self.request(Request::CreateTask(new)).await? {
            Response::Task { task } => Ok(*task),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Picks the Account `task`'s first message takes it to.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: the
    /// Task has started, is in a Project, another Account started it, or
    /// the Machine isn't signed in to `account`.
    pub async fn set_account(
        &self,
        task: TaskId,
        account: AccountChoice,
    ) -> Result<(), ClientError> {
        self.done(Request::SetAccount { task, account }).await
    }

    /// Moves `thing` to `account` and has the first server remove it for
    /// good.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, with
    /// the reason: Computer use runs, a Task in it is shared, it is in a
    /// Project, it lives there already, or that Account removed it before.
    pub async fn move_to_account(
        &self,
        thing: AccountThing,
        account: AccountChoice,
    ) -> Result<(), ClientError> {
        self.done(Request::MoveToAccount(AccountMove { thing, account }))
            .await
    }

    /// For each of `paths`, in order, the warning a message in `task` gets
    /// for taking it from another Account's things, or `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or doesn't know
    /// the Task.
    pub async fn account_reach(
        &self,
        task: TaskId,
        paths: Vec<PathBuf>,
    ) -> Result<Vec<Option<ReachWarning>>, ClientError> {
        match self.request(Request::AccountReach { task, paths }).await? {
            Response::AccountReach { warnings } => Ok(warnings),
            _ => Err(ClientError::Unexpected),
        }
    }
}
