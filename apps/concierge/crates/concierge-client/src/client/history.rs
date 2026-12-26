//! A Task's history, and subscriptions to a Task and to the Task list.

use concierge_core::TaskId;
use concierge_protocol::{
    AnswerId, Entry, EntryId, HistoryCursor, HistoryPage, Request, Response, TaskInfo, TaskState,
};

use super::{Client, HISTORY_PAGE};
use crate::error::ClientError;
use crate::subscription::{Live, TaskListSubscription, TaskSubscription};

impl Client {
    /// A page of `task`'s history, newest first, ending just before
    /// `before`, or at the newest entry when it's `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn history(
        &self,
        task: TaskId,
        before: Option<HistoryCursor>,
        limit: u32,
    ) -> Result<HistoryPage, ClientError> {
        match self
            .request(Request::History {
                task,
                before,
                limit,
            })
            .await?
        {
            Response::History { page } => Ok(page),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `task`'s history up to and including `last`, oldest first: what a
    /// view shows before the updates of a subscription whose
    /// [`TaskState::last_entry`] is `last`. Empty when `last` is `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, and
    /// [`ClientError::Unexpected`] when `last` isn't in the history.
    pub async fn history_until(
        &self,
        task: TaskId,
        last: Option<EntryId>,
    ) -> Result<Vec<Entry>, ClientError> {
        let Some(last) = last else {
            return Ok(Vec::new());
        };
        let mut entries = Vec::new();
        let mut reached = false;
        let mut before = None;
        loop {
            let page = self.history(task, before, HISTORY_PAGE).await?;
            for entry in page.entries {
                reached |= entry.id == last;
                // Entries newer than `last` arrive as updates instead.
                if reached {
                    entries.push(entry);
                }
            }
            match page.older {
                Some(older) => before = Some(older),
                None => break,
            }
        }
        if !reached {
            return Err(ClientError::Unexpected);
        }
        entries.reverse();
        Ok(entries)
    }

    /// Subscribes to `task`: its state now, then every change.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Task.
    pub async fn subscribe_task(&self, task: TaskId) -> Result<TaskSubscription, ClientError> {
        let (live, state) = self.open_task_subscription(task, None).await?;
        Ok(TaskSubscription::new(self.clone(), task, live, state))
    }

    /// Follows `task`: its history so far, oldest first, and a subscription
    /// to everything after. Together they hold every entry once.
    ///
    /// # Errors
    ///
    /// As [`Client::subscribe_task`].
    pub async fn attach(
        &self,
        task: TaskId,
    ) -> Result<(Vec<Entry>, TaskSubscription), ClientError> {
        let subscription = self.subscribe_task(task).await?;
        let history = self
            .history_until(task, subscription.state().last_entry)
            .await?;
        Ok((history, subscription))
    }

    /// Subscribes to the Task list: every Task now, then each one that
    /// changes.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_task_list(&self) -> Result<TaskListSubscription, ClientError> {
        let (live, tasks) = self.open_task_list_subscription().await?;
        Ok(TaskListSubscription::new(self.clone(), live, tasks))
    }

    /// Opens `task` through this client, asking what became of `showing`, the
    /// answer on screen when an earlier subscription dropped. Returns its route
    /// and initial state, or a client error.
    pub(crate) async fn open_task_subscription(
        &self,
        task: TaskId,
        showing: Option<AnswerId>,
    ) -> Result<(Live, TaskState), ClientError> {
        self.connection()
            .await?
            .subscribe(
                Request::SubscribeTask { task, showing },
                |response| match response {
                    Response::TaskSubscribed { state } => Some(*state),
                    _ => None,
                },
            )
            .await
    }

    /// Opens through this client and returns its route and initial state, or a client error.
    pub(crate) async fn open_task_list_subscription(
        &self,
    ) -> Result<(Live, Vec<TaskInfo>), ClientError> {
        self.connection()
            .await?
            .subscribe(Request::SubscribeTaskList, |response| match response {
                Response::TaskListSubscribed { tasks } => Some(tasks),
                _ => None,
            })
            .await
    }
}
