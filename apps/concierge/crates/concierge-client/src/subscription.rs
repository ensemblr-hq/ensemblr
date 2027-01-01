//! Subscriptions that survive a dropped connection.

use crate::client::Client;
pub(crate) use crate::connection::Live;
use crate::error::ClientError;
use concierge_core::TaskId;
use concierge_protocol::{AnswerId, ComputerUseState, TaskInfo, TaskState, Update};
use ensemblr_socket::Step;
use std::fmt;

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
    live: Live,
    state: TaskState,
    /// The last answer the updates said started, which a new subscription asks
    /// about.
    showing: Option<AnswerId>,
}

/// The answer being written as of `state`. Returns `None` while none is.
fn being_written(state: &TaskState) -> Option<AnswerId> {
    let answer = state.partial.as_ref().and(state.answers.last());
    answer.map(|answer| answer.id)
}

impl fmt::Debug for TaskSubscription {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TaskSubscription")
            .field("task", &self.task)
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl TaskSubscription {
    /// Owns `live` with its `client`, identity and opening state until dropped.
    pub(crate) fn new(client: Client, task: TaskId, live: Live, state: TaskState) -> Self {
        let showing = being_written(&state);
        Self {
            client,
            task,
            live,
            state,
            showing,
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
        let (client, task, showing) = (&self.client, self.task, self.showing);
        let followed = self
            .live
            .follow(
                &mut self.state,
                || client.open_task_subscription(task, showing),
                ClientError::is_transient,
            )
            .await?;
        Ok(match followed {
            Step::Update(update) => {
                if let Update::AnswerStarted { answer } = &update {
                    self.showing = Some(*answer);
                }
                TaskEvent::Update(update)
            }
            Step::Disconnected => TaskEvent::Disconnected,
            Step::Resubscribed(state) => {
                self.showing = being_written(&state);
                TaskEvent::Resubscribed(state)
            }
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
    /// The models a Harness offers changed. Ask for them again with
    /// [`Client::new_task_defaults`](crate::Client::new_task_defaults).
    ModelsChanged,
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
    live: Live,
    tasks: Vec<TaskInfo>,
}

impl fmt::Debug for TaskListSubscription {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TaskListSubscription")
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl TaskListSubscription {
    /// Owns `live` with its `client`, identity and opening state until dropped.
    pub(crate) const fn new(client: Client, live: Live, tasks: Vec<TaskInfo>) -> Self {
        Self {
            client,
            live,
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
        let client = &self.client;
        loop {
            let update = match self
                .live
                .follow(
                    &mut self.tasks,
                    || client.open_task_list_subscription(),
                    ClientError::is_transient,
                )
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(TaskListEvent::Disconnected),
                Step::Resubscribed(state) => {
                    return Ok(TaskListEvent::Resubscribed(state));
                }
            };
            match update {
                Update::TaskChanged { task } => return Ok(TaskListEvent::Changed(task)),
                Update::TaskDeleted { task } => return Ok(TaskListEvent::Deleted(task)),
                Update::ConnectorsChanged => return Ok(TaskListEvent::ConnectorsChanged),
                Update::ProjectsChanged => return Ok(TaskListEvent::ProjectsChanged),
                Update::AutomationsChanged => return Ok(TaskListEvent::AutomationsChanged),
                Update::ModelsChanged => return Ok(TaskListEvent::ModelsChanged),
                _ => {}
            }
        }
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
    live: Live,
    state: ComputerUseState,
}

impl fmt::Debug for ComputerUseSubscription {
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComputerUseSubscription")
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl ComputerUseSubscription {
    /// Owns `live` with its `client`, identity and opening state until dropped.
    pub(crate) const fn new(client: Client, live: Live, state: ComputerUseState) -> Self {
        Self {
            client,
            live,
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
        let followed = self
            .live
            .follow(
                &mut self.state,
                || client.open_computer_use_subscription(),
                ClientError::is_transient,
            )
            .await?;
        Ok(match followed {
            Step::Update(update) => ComputerUseEvent::Update(update),
            Step::Disconnected => ComputerUseEvent::Disconnected,
            Step::Resubscribed(state) => ComputerUseEvent::Resubscribed(state),
        })
    }
}
