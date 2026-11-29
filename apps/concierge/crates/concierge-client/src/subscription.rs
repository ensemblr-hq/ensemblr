//! Subscriptions that survive a dropped connection.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::TaskId;
use concierge_protocol::{ComputerUseState, RequestId, TaskInfo, TaskState, Update};
use tokio::sync::mpsc;
use tokio::time::sleep;

use crate::client::Client;
use crate::connection::Connection;
use crate::error::ClientError;

/// The first wait before reconnecting. It doubles up to [`RETRY_MAX`].
const RETRY_START: Duration = Duration::from_millis(100);
const RETRY_MAX: Duration = Duration::from_secs(2);

/// Calls `open` until it succeeds, waiting [`RETRY_START`] after the first
/// transient failure and twice as long after each next one, up to
/// [`RETRY_MAX`]. Cancel safe: nothing is kept between tries.
pub(crate) async fn reopen<T, F>(mut open: impl FnMut() -> F) -> Result<T, ClientError>
where
    F: Future<Output = Result<T, ClientError>>,
{
    let mut pause = RETRY_START;
    loop {
        match open().await {
            Ok(opened) => return Ok(opened),
            Err(error) if error.is_transient() => {
                tracing::debug!(%error, "the daemon is still unreachable");
                sleep(pause).await;
                pause = (pause * 2).min(RETRY_MAX);
            }
            Err(error) => return Err(error),
        }
    }
}

/// What [`follow`] saw: the shape both [`TaskEvent`] and
/// [`ComputerUseEvent`] share.
#[expect(
    clippy::large_enum_variant,
    reason = "it becomes one of those events at once, which keep the update unboxed too"
)]
enum Followed<S> {
    Update(Update),
    Disconnected,
    Resubscribed(S),
}

/// The next update on `live`; once it ends, [`Followed::Disconnected`],
/// and on the call after that, `open` again, keeping its state in `state`.
async fn follow<S: Clone, F>(
    live: &mut Option<Live>,
    state: &mut S,
    open: impl FnMut() -> F,
) -> Result<Followed<S>, ClientError>
where
    F: Future<Output = Result<(Live, S), ClientError>>,
{
    if let Some(current) = live {
        if let Some(update) = current.updates.recv().await {
            return Ok(Followed::Update(update));
        }
        *live = None;
        return Ok(Followed::Disconnected);
    }
    let (opened, fresh) = reopen(open).await?;
    *live = Some(opened);
    state.clone_from(&fresh);
    Ok(Followed::Resubscribed(fresh))
}

/// A subscription on an open connection. Dropping it ends the
/// subscription.
pub(crate) struct Live {
    connection: Arc<Connection>,
    id: RequestId,
    updates: mpsc::Receiver<Update>,
}

impl Live {
    pub(crate) const fn new(
        connection: Arc<Connection>,
        id: RequestId,
        updates: mpsc::Receiver<Update>,
    ) -> Self {
        Self {
            connection,
            id,
            updates,
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.connection.end(self.id);
    }
}

/// What a [`TaskSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "events are read one at a time, so boxing the state would only add an allocation \
              to every resubscription"
)]
pub enum TaskEvent {
    /// Something changed in the Task.
    Update(Update),
    /// The connection dropped, or this client fell too far behind the
    /// updates. The next call to [`TaskSubscription::next`] subscribes
    /// again.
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
        let (client, task) = (&self.client, self.task);
        let followed = follow(&mut self.live, &mut self.state, || {
            client.open_task_subscription(task)
        })
        .await?;
        Ok(match followed {
            Followed::Update(update) => TaskEvent::Update(update),
            Followed::Disconnected => TaskEvent::Disconnected,
            Followed::Resubscribed(state) => TaskEvent::Resubscribed(state),
        })
    }
}

/// What a [`TaskListSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "events are read one at a time, so boxing the Task would only add an allocation \
              to every change"
)]
pub enum TaskListEvent {
    /// A Task was created or changed.
    Changed(TaskInfo),
    /// A Task was deleted.
    Deleted(TaskId),
    /// The Connectors changed: a `claude` reported them, or what the
    /// defaults, a Project, an Automation or a Task say about them did.
    /// Ask for them again with [`Client::connectors`](crate::Client::connectors).
    ConnectorsChanged,
    /// The Projects changed, here or on another Machine. Ask for them again with
    /// [`Client::list_projects`](crate::Client::list_projects).
    ProjectsChanged,
    /// The Automations changed, here or on another Machine. Ask for them again with
    /// [`Client::list_automations`](crate::Client::list_automations).
    AutomationsChanged,
    /// The connection dropped, or this client fell too far behind the
    /// updates. The next call to [`TaskListSubscription::next`] subscribes
    /// again.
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
                match update {
                    Update::TaskChanged { task } => return Ok(TaskListEvent::Changed(task)),
                    Update::TaskDeleted { task } => return Ok(TaskListEvent::Deleted(task)),
                    Update::ConnectorsChanged => return Ok(TaskListEvent::ConnectorsChanged),
                    Update::ProjectsChanged => return Ok(TaskListEvent::ProjectsChanged),
                    Update::AutomationsChanged => return Ok(TaskListEvent::AutomationsChanged),
                    _ => {}
                }
            }
            self.live = None;
            return Ok(TaskListEvent::Disconnected);
        }
        let (live, tasks) = reopen(|| self.client.open_task_list_subscription()).await?;
        self.live = Some(live);
        self.tasks.clone_from(&tasks);
        Ok(TaskListEvent::Resubscribed(tasks))
    }
}

/// What a [`ComputerUseSubscription`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "events are read one at a time, so boxing the update would only add an allocation \
              to every one"
)]
pub enum ComputerUseEvent {
    /// A consent question, or an overlay to show or hide: one of
    /// [`Update::ComputerUseConsent`], [`Update::ComputerUseConsentResolved`]
    /// and [`Update::ComputerUseOverlay`].
    Update(Update),
    /// The connection dropped. The daemon stopped every session and
    /// withdrew every question meanwhile, since no host was left. The next
    /// call to [`ComputerUseSubscription::next`] registers again.
    Disconnected,
    /// Registered again after a dropped connection, starting from this
    /// state.
    Resubscribed(ComputerUseState),
}

/// Holds this client's place as an overlay host for Computer use. Dropping
/// it ends the registration; Computer use refuses to start while no host
/// holds one.
pub struct ComputerUseSubscription {
    client: Client,
    live: Option<Live>,
    state: ComputerUseState,
}

impl fmt::Debug for ComputerUseSubscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComputerUseSubscription")
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl ComputerUseSubscription {
    pub(crate) const fn new(client: Client, live: Live, state: ComputerUseState) -> Self {
        Self {
            client,
            live: Some(live),
            state,
        }
    }

    /// What was waiting and on screen when the registration last started.
    #[must_use]
    pub const fn state(&self) -> &ComputerUseState {
        &self.state
    }

    /// The next consent question or overlay change, reconnecting like
    /// [`TaskSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix.
    pub async fn next(&mut self) -> Result<ComputerUseEvent, ClientError> {
        let client = &self.client;
        let followed = follow(&mut self.live, &mut self.state, || {
            client.open_computer_use_subscription()
        })
        .await?;
        Ok(match followed {
            Followed::Update(update) => ComputerUseEvent::Update(update),
            Followed::Disconnected => ComputerUseEvent::Disconnected,
            Followed::Resubscribed(state) => ComputerUseEvent::Resubscribed(state),
        })
    }
}
