//! Every Task the daemon knows, and the clients watching the Task list.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use concierge_claude::CliBackend;
use concierge_core::{Access, AccessLevel, ApprovalMode, ClaudeSessionId, ProjectId, Task, TaskId};
use concierge_protocol::{
    EntryId, Failure, FailureKind, HistoryCursor, HistoryPage, OutputInfo, RequestId, TaskInfo,
    TaskStatus, Update,
};
use concierge_store::{Event, MAX_PAGE, Reader, StoreError, TaskEvent};
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::connection::{ConnectionId, Subscriber};
use crate::folder;
use crate::layout::Layout;
use crate::notify::Notifier;
use crate::store::{StoreFailure, StoreHandle};
use crate::task::{self, Initial, Sandboxing, TaskHandle, record};

/// What every Task's actor shares.
pub(crate) struct Shared {
    pub(crate) store: StoreHandle,
    /// Runs `claude`, or `None` when it couldn't be found.
    pub(crate) backend: Option<CliBackend>,
    pub(crate) layout: Layout,
    pub(crate) notifier: Arc<dyn Notifier>,
    /// What Tasks below Full access run in.
    pub(crate) sandboxing: Sandboxing,
    /// Subscribers to the Task list.
    list: Mutex<Vec<Subscriber>>,
    /// The status of every Task with an actor. A Task without one is idle.
    statuses: Mutex<HashMap<TaskId, TaskStatus>>,
    /// Set once the daemon starts stopping.
    stopping: AtomicBool,
}

impl Shared {
    pub(crate) fn new(
        store: StoreHandle,
        backend: Option<CliBackend>,
        layout: Layout,
        notifier: Arc<dyn Notifier>,
        sandboxing: Sandboxing,
    ) -> Self {
        Self {
            store,
            backend,
            layout,
            notifier,
            sandboxing,
            list: Mutex::default(),
            statuses: Mutex::default(),
            stopping: AtomicBool::new(false),
        }
    }

    /// Whether the daemon is stopping, so what waits is about to be
    /// withdrawn rather than worth a notification.
    pub(crate) fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Relaxed)
    }

    /// Tells the Task list's subscribers that `task` changed.
    pub(crate) fn publish(&self, task: &TaskInfo) {
        lock(&self.statuses).insert(task.id, task.status.clone());
        lock(&self.list)
            .retain(|subscriber| subscriber.send(Update::TaskChanged { task: task.clone() }));
    }

    /// Whether a Task can run at `level`: below Full access it needs a
    /// sandbox.
    pub(crate) fn require_sandbox(&self, level: AccessLevel) -> Result<(), Failure> {
        match &self.sandboxing.sandbox {
            Err(unavailable) if level != AccessLevel::FullAccess => Err(Failure::new(
                FailureKind::SandboxUnavailable,
                unavailable.to_string(),
            )),
            _ => Ok(()),
        }
    }

    fn status(&self, task: TaskId) -> TaskStatus {
        lock(&self.statuses)
            .get(&task)
            .cloned()
            .unwrap_or(TaskStatus::Idle)
    }
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared")
            .field("backend", &self.backend)
            .field("layout", &self.layout)
            .field("sandboxing", &self.sandboxing)
            .finish_non_exhaustive()
    }
}

/// Every Task the daemon knows. A Task's actor starts the first time a
/// client asks for it and runs until the daemon stops.
#[derive(Debug)]
pub(crate) struct Registry {
    pub(crate) shared: Arc<Shared>,
    /// Locked across the store read that loads a Task, so two requests for
    /// the same Task never start two actors.
    tasks: tokio::sync::Mutex<HashMap<TaskId, TaskHandle>>,
    /// Held while a Project changes, so a change is read and written as
    /// one step.
    pub(crate) projects: tokio::sync::Mutex<()>,
}

impl Registry {
    pub(crate) fn new(shared: Shared) -> Self {
        Self {
            shared: Arc::new(shared),
            tasks: tokio::sync::Mutex::default(),
            projects: tokio::sync::Mutex::default(),
        }
    }

    /// Every Task, the most recently active first.
    pub(crate) async fn list(&self, archived: bool) -> Result<Vec<TaskInfo>, Failure> {
        let summaries = self
            .shared
            .store
            .read(Reader::tasks)
            .await
            .map_err(|error| internal(&error))?;
        Ok(summaries
            .iter()
            .filter(|summary| archived || !summary.archived)
            .map(|summary| record::task_info(summary, self.shared.status(summary.task.id())))
            .collect())
    }

    /// Starts a new Task at `access`, in `project` if it's given and with
    /// `folders` attached.
    pub(crate) async fn create(
        &self,
        access: AccessLevel,
        approval_mode: ApprovalMode,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
    ) -> Result<TaskInfo, Failure> {
        self.shared.require_sandbox(access)?;
        let mut task = Task::new(
            TaskId::from_uuid(Uuid::now_v7()),
            ClaudeSessionId::from_uuid(Uuid::new_v4()),
            Access::new(access),
            approval_mode,
        );
        if let Some(project) = project {
            self.project(project).await?;
            task = task.in_project(project);
        }
        for path in folders {
            task = task.with_folder(folder::resolve(&path).await?);
        }
        let id = task.id();
        let mut tasks = self.tasks.lock().await;
        let recorded = self
            .shared
            .store
            .append(vec![TaskEvent::Created(task.clone()).into()])
            .await
            .map_err(|error| internal(&error))?;
        let created = recorded
            .first()
            .ok_or_else(|| Failure::new(FailureKind::Internal, "The new Task wasn't saved."))?;
        let at = created.at.wall_millis();
        let info = TaskInfo {
            id,
            title: None,
            archived: false,
            project: task.project(),
            folders: record::folder_paths(task.own_folders()),
            access: task.access().level(),
            approval_mode,
            status: TaskStatus::Idle,
            created: at,
            last_activity: at,
        };
        let initial = Initial {
            task,
            title: None,
            archived: false,
            created: at,
            last_activity: at,
            last_entry: record::entry(created).map(|entry| entry.id),
            resume: false,
        };
        tasks.insert(id, task::spawn(Arc::clone(&self.shared), initial));
        self.shared.publish(&info);
        tracing::info!(task = %id, "created a task");
        Ok(info)
    }

    /// The actor of `task`, started now if it hasn't been yet.
    pub(crate) async fn task(&self, task: TaskId) -> Result<TaskHandle, Failure> {
        let mut tasks = self.tasks.lock().await;
        if let Some(handle) = tasks.get(&task) {
            return Ok(handle.clone());
        }
        let initial = self
            .shared
            .store
            .read(move |reader| load(reader, task))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        let handle = task::spawn(Arc::clone(&self.shared), initial);
        tasks.insert(task, handle.clone());
        Ok(handle)
    }

    /// The files `task` created or changed, by path.
    pub(crate) async fn outputs(&self, task: TaskId) -> Result<Vec<OutputInfo>, Failure> {
        let outputs = self
            .shared
            .store
            .read(move |reader| {
                if reader.task(task)?.is_none() {
                    return Ok(None);
                }
                reader.outputs(task).map(Some)
            })
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        Ok(outputs
            .iter()
            .map(|output| OutputInfo {
                path: output.path().to_owned(),
                change: output.change(),
            })
            .collect())
    }

    /// Tells every running Task that `project`'s Folders changed. Those in
    /// it start `claude` again before their next message, to pick the
    /// Folders up.
    pub(crate) async fn project_changed(&self, project: ProjectId) {
        for handle in self.tasks.lock().await.values() {
            handle.project_changed(project);
        }
    }

    /// A page of `task`'s history, newest first.
    pub(crate) async fn history(
        &self,
        task: TaskId,
        before: Option<HistoryCursor>,
        limit: u32,
    ) -> Result<HistoryPage, Failure> {
        let before = match before {
            Some(token) => Some(record::parse_cursor(&token).ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    "That history cursor didn't come from this daemon.",
                )
            })?),
            None => None,
        };
        let limit = usize::try_from(limit).unwrap_or(MAX_PAGE).min(MAX_PAGE);
        let page = self
            .shared
            .store
            .read(move |reader| {
                if reader.task(task)?.is_none() {
                    return Ok(None);
                }
                reader.history(task, before, limit).map(Some)
            })
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        Ok(record::page(&page, record::PAGE_BUDGET))
    }

    /// Adds a subscriber to the Task list. Add it before reading the list
    /// it starts from, so a change made meanwhile arrives as an update
    /// rather than going missing.
    pub(crate) fn subscribe_list(&self, subscriber: Subscriber) {
        lock(&self.shared.list).push(subscriber);
    }

    pub(crate) fn unsubscribe_list(&self, connection: ConnectionId, subscription: RequestId) {
        lock(&self.shared.list).retain(|subscriber| !subscriber.is(connection, subscription));
    }

    /// Marks the daemon as stopping, before its connections close.
    pub(crate) fn begin_stop(&self) {
        self.shared.stopping.store(true, Ordering::Relaxed);
    }

    /// Stops every Task's `claude`, all at once, and ends their actors.
    pub(crate) async fn stop(&self) {
        let handles: Vec<TaskHandle> = self
            .tasks
            .lock()
            .await
            .drain()
            .map(|(_, handle)| handle)
            .collect();
        let mut stopping = JoinSet::new();
        for handle in handles {
            stopping.spawn(async move { handle.stop().await });
        }
        while stopping.join_next().await.is_some() {}
    }
}

/// A Task from the store as its actor starts it, or `None` if the store
/// doesn't know it.
fn load(reader: &Reader, task: TaskId) -> Result<Option<Initial>, StoreError> {
    let Some(summary) = reader.task(task)? else {
        return Ok(None);
    };
    let (last_entry, resume) = history_facts(reader, task)?;
    Ok(Some(Initial {
        title: summary.title.as_ref().map(ToString::to_string),
        archived: summary.archived,
        created: summary.created.wall_millis(),
        last_activity: summary.last_activity.wall_millis(),
        task: summary.task,
        last_entry,
        resume,
    }))
}

/// The newest entry in `task`'s history, and whether Claude ever worked on
/// it, which means its Claude Code session exists to resume.
fn history_facts(reader: &Reader, task: TaskId) -> Result<(Option<EntryId>, bool), StoreError> {
    let mut last_entry = None;
    let mut before = None;
    loop {
        let page = reader.history(task, before, MAX_PAGE)?;
        for recorded in &page.entries {
            if last_entry.is_none() {
                last_entry = record::entry(recorded).map(|entry| entry.id);
            }
            if matches!(recorded.event, Event::Activity(_)) {
                // The newest entry comes no later than the newest activity.
                return Ok((last_entry, true));
            }
        }
        match page.older {
            Some(older) => before = Some(older),
            None => return Ok((last_entry, false)),
        }
    }
}

fn unknown_task(task: TaskId) -> Failure {
    Failure::new(FailureKind::UnknownTask, format!("There's no Task {task}."))
}

pub(crate) fn internal(error: &StoreFailure) -> Failure {
    tracing::error!(%error, "the history store failed");
    Failure::new(
        FailureKind::Internal,
        format!("The history store failed: {error}"),
    )
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
