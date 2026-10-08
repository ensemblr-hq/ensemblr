//! Subscriptions that survive a dropped connection.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::TaskId;
use concierge_protocol::{Request, RequestId, TaskInfo, TaskState, Update};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::time::sleep;

use crate::client::Client;
use crate::connection::Connection;
use crate::error::ClientError;

/// The first wait before reconnecting. It doubles up to [`RETRY_MAX`].
const RETRY_START: Duration = Duration::from_millis(100);
const RETRY_MAX: Duration = Duration::from_secs(2);

/// A subscription on an open connection.
pub(crate) struct Live {
    connection: Arc<Connection>,
    id: RequestId,
    updates: mpsc::UnboundedReceiver<Update>,
}

impl Live {
    pub(crate) const fn new(
        connection: Arc<Connection>,
        id: RequestId,
        updates: mpsc::UnboundedReceiver<Update>,
    ) -> Self {
        Self {
            connection,
            id,
            updates,
        }
    }

    /// Tells the daemon to stop sending, without waiting for it.
    fn end(self) {
        self.connection.forget(self.id);
        if self.connection.is_closed() {
            return;
        }
        if let Ok(runtime) = Handle::try_current() {
            let Self { connection, id, .. } = self;
            runtime.spawn(async move {
                // The connection closing ends the subscription anyway.
                let _ended = connection
                    .request(Request::Unsubscribe { subscription: id })
                    .await;
            });
        }
    }
}

/// What a [`TaskSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskEvent {
    /// Something changed in the Task.
    Update(Update),
    /// The connection dropped. The next call to
    /// [`TaskSubscription::next`] reconnects.
    Disconnected,
    /// The subscription is back after a dropped connection, starting from
    /// this state. Updates may have been missed, so read the history again
    /// up to [`TaskState::last_entry`].
    Resubscribed(TaskState),
}

/// Follows one Task. Dropping it ends the subscription.
pub struct TaskSubscription {
    client: Client,
    task: TaskId,
    live: Option<Live>,
    state: TaskState,
}

impl fmt::Debug for TaskSubscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TaskSubscription")
            .field("task", &self.task)
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl TaskSubscription {
    pub(crate) const fn new(client: Client, task: TaskId, live: Live, state: TaskState) -> Self {
        Self {
            client,
            task,
            live: Some(live),
            state,
        }
    }

    /// The Task.
    #[must_use]
    pub const fn task(&self) -> TaskId {
        self.task
    }

    /// The Task's state when the subscription last started.
    #[must_use]
    pub const fn state(&self) -> &TaskState {
        &self.state
    }

    /// The next change. After a [`TaskEvent::Disconnected`], it waits for
    /// the daemon to come back, retrying with a growing pause, and then
    /// reports [`TaskEvent::Resubscribed`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix: the Task is gone, or the
    /// daemon now speaks another protocol version.
    pub async fn next(&mut self) -> Result<TaskEvent, ClientError> {
        if let Some(live) = &mut self.live {
            if let Some(update) = live.updates.recv().await {
                return Ok(TaskEvent::Update(update));
            }
            self.live = None;
            return Ok(TaskEvent::Disconnected);
        }
        let mut pause = RETRY_START;
        loop {
            match self.client.open_task_subscription(self.task).await {
                Ok((live, state)) => {
                    self.live = Some(live);
                    self.state = state.clone();
                    return Ok(TaskEvent::Resubscribed(state));
                }
                Err(error) if error.is_transient() => {
                    tracing::debug!(%error, "the daemon is still unreachable");
                    sleep(pause).await;
                    pause = (pause * 2).min(RETRY_MAX);
                }
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for TaskSubscription {
    fn drop(&mut self) {
        if let Some(live) = self.live.take() {
            live.end();
        }
    }
}

/// What a [`TaskListSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskListEvent {
    /// A Task was created or changed.
    Changed(TaskInfo),
    /// The connection dropped. The next call to
    /// [`TaskListSubscription::next`] reconnects.
    Disconnected,
    /// The subscription is back after a dropped connection, starting from
    /// this list.
    Resubscribed(Vec<TaskInfo>),
}

/// Follows the Task list. Dropping it ends the subscription.
pub struct TaskListSubscription {
    client: Client,
    live: Option<Live>,
    tasks: Vec<TaskInfo>,
}

impl fmt::Debug for TaskListSubscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TaskListSubscription")
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl TaskListSubscription {
    pub(crate) const fn new(client: Client, live: Live, tasks: Vec<TaskInfo>) -> Self {
        Self {
            client,
            live: Some(live),
            tasks,
        }
    }

    /// The Tasks when the subscription last started, the most recently
    /// active first.
    #[must_use]
    pub fn tasks(&self) -> &[TaskInfo] {
        &self.tasks
    }

    /// The next change, reconnecting like [`TaskSubscription::next`]. Cancel
    /// safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix.
    pub async fn next(&mut self) -> Result<TaskListEvent, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.updates.recv().await {
                if let Update::TaskChanged { task } = update {
                    return Ok(TaskListEvent::Changed(task));
                }
            }
            self.live = None;
            return Ok(TaskListEvent::Disconnected);
        }
        let mut pause = RETRY_START;
        loop {
            match self.client.open_task_list_subscription().await {
                Ok((live, tasks)) => {
                    self.live = Some(live);
                    self.tasks.clone_from(&tasks);
                    return Ok(TaskListEvent::Resubscribed(tasks));
                }
                Err(error) if error.is_transient() => {
                    sleep(pause).await;
                    pause = (pause * 2).min(RETRY_MAX);
                }
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for TaskListSubscription {
    fn drop(&mut self) {
        if let Some(live) = self.live.take() {
            live.end();
        }
    }
}
