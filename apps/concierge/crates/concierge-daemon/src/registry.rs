//! Every Task the daemon knows, and the clients watching the Task list.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use concierge_core::{
    AccessLevel, AccountChoice, EnsemblrProject, Folder, FolderMode, Harness, MachineId, Project,
    ProjectId, RunId, SessionId, Task, TaskId,
};
use concierge_event::{Event, Recorded, TaskEvent};
use concierge_protocol::{
    Failure, FailureKind, GrantStatus, NewTask, OutputInfo, RequestId, TaskInfo, TaskStatus, Update,
};
use concierge_store::{Reader, StoreError, TaskSharing, Thing};
use ensemblr_claude::CliBackend;
use ensemblr_codex::CodexBackend;
use ensemblr_harness::Session as _;
use ensemblr_muse::MuseBackend;
use ensemblr_pi::PiBackend;
use ensemblr_socket::tasks::Tasks;
use ensemblr_update::daemon::Admitted;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::account::Accounts;
use crate::automation::{Clock, TriggerBoard};
use crate::claude_setup::ClaudeSetup;
use crate::computer_use::Broker;
use crate::config::WarmSpareSetup;
use crate::connection::{ConnectionId, Subscriber};
use crate::connectors::CatalogProbes;
use crate::diagnostics::Process;
use crate::folder;
use crate::grants;
use crate::layout::Layout;
use crate::notify::Notifier;
use crate::options::{self, Offered};
use crate::remembered;
use crate::restart::Restart;
use crate::setup_fixes::SetupFixes;
use crate::spare::{Adoption, Reserve};
use crate::storage;
use crate::store::{StoreFailure, StoreHandle};
use crate::sync::Hub;
use crate::sync::files::{self, FileSync, FolderMap, Listing};
use crate::sync::machine_name;
use crate::task::outputs::Roots;
use crate::task::{self, Conversation, Initial, Sandboxing, TaskHandle, Warm, record};

mod builders;
mod history;
mod shared;

/// What every Task's actor shares.
pub(crate) struct Shared {
    /// The tasks no handle is kept of, dropped if one keeps the store open at
    /// shutdown.
    pub(crate) tasks: Tasks,
    pub(crate) updates: crate::updates::LocalUpdates,
    pub(crate) store: StoreHandle,
    /// Runs `claude`, or `None` when it couldn't be found.
    pub(crate) backend: Option<CliBackend>,
    /// Runs `codex app-server`, or `None` when the daemon found no `codex`
    /// (ADR 0087).
    pub(crate) codex: Option<CodexBackend>,
    /// Runs `muse serve`, or `None` when the daemon found no `muse`.
    pub(crate) muse: Option<MuseBackend>,
    /// Runs `pi --mode rpc`, or `None` when the daemon found no `pi`
    /// (ADR 0089).
    pub(crate) pi: Option<PiBackend>,
    /// Looking for a `claude` the daemon started without, and the sign-in
    /// it started (ADR 0050).
    pub(crate) claude_setup: ClaudeSetup,
    /// Installing Claude Code and Codex, and signing in to Codex, when
    /// the user asks (ADR 0199).
    pub(crate) setup_fixes: SetupFixes,
    pub(crate) layout: Layout,
    pub(crate) notifier: Arc<dyn Notifier>,
    /// What Tasks below Full access run in.
    pub(crate) sandboxing: Sandboxing,
    /// The port of the local webhook server, which Automations' webhook
    /// URLs point at.
    pub(crate) webhook_port: u16,
    /// The wall clock the trigger engine checks schedules against.
    pub(crate) clock: Arc<dyn Clock>,
    /// What the trigger engine knows about every Trigger.
    pub(crate) triggers: TriggerBoard,
    /// Every Task's Computer use.
    pub(crate) computer_use: Arc<Broker>,
    /// When the daemon started, the socket it bound and where it logs.
    pub(crate) process: Process,
    /// The command that runs the terminal client, which a Task at Full
    /// access is told about, or `None` to tell no Task (ADR 0036).
    pub(crate) terminal_client: Option<PathBuf>,
    /// The `PATH` the user's login shell gave the Harness the daemon found,
    /// or `None` when it has none to give.
    pub(crate) login_path: Option<OsString>,
    /// Subscribers to the Task list.
    list: Mutex<Vec<Subscriber>>,
    /// The status of every Task that isn't idle and has been published, but
    /// those at work on another Machine. A Task not in it is idle, or at work
    /// elsewhere; see [`Shared::status`].
    statuses: Mutex<HashMap<TaskId, TaskStatus>>,
    /// Tasks with acknowledged messages waiting in memory (ADR 0077).
    held_work: Mutex<HashSet<TaskId>>,
    /// The restart a client asked for, if any.
    pub(crate) restart: Restart,
    /// The models and slash commands the latest `claude` offered.
    pub(crate) offered: Offered,
    /// The models the latest `codex` offered (ADR 0087).
    pub(crate) codex_offered: Offered,
    /// The models the latest `muse` offered.
    pub(crate) muse_offered: Offered,
    /// The models the latest `pi` offered, Anthropic's left out (ADR 0089).
    pub(crate) pi_offered: Offered,
    /// Read while a Task or an Automation is recorded in a Project, and
    /// written while a Project's deletion is, so nothing lands in a Project
    /// after it's deleted.
    pub(crate) project_deletions: tokio::sync::RwLock<()>,
    /// Held while the defaults for new Tasks change, from the reads a change
    /// is based on to its write, so Settings and a remembered choice never
    /// overwrite each other.
    pub(crate) defaults: tokio::sync::Mutex<()>,
    /// Held while the hosts in `sandbox.json` change, from reading the file
    /// to replacing it, so two changes can't drop each other's hosts.
    pub(crate) network_settings: tokio::sync::Mutex<()>,
    /// Held while files go to the trash, from the scan that allows each to
    /// the move (ADR 0051).
    pub(crate) storage: tokio::sync::Mutex<()>,
    /// Held while the catalog of Connectors or their defaults change, from
    /// the read a change is based on to its write, so two `claude`s
    /// reporting at once, or two changes to the defaults, can't undo each
    /// other (ADR 0056).
    pub(crate) connectors: tokio::sync::Mutex<()>,
    /// The catalog probes: whether they run, and when each directory was
    /// last probed (ADR 0056).
    pub(crate) probes: CatalogProbes,
    /// This Machine's Accounts on Sync servers (ADR 0065, 0097).
    pub(crate) accounts: Accounts,
    /// What the sync engines share: the turns other Machines run, how far
    /// each server holds its Account's stream (ADR 0073, 0077).
    pub(crate) sync: Hub,
    /// What the sync of Scratches, transcripts, Instructions and Memory
    /// keeps while the daemon runs (ADR 0074, 0075).
    pub(crate) files: FileSync,
    /// Concierge Skills as the daemon writes them for every Harness
    /// (ADR 0090).
    pub(crate) skills: crate::skills::Written,
    /// What wakes the worker that finishes moves to another Account on
    /// the servers (ADR 0097).
    pub(crate) moves: crate::sync::Moves,
    /// The Ensemblr Connector's link to Ensemblr, and the Bridge Task
    /// (ADR 0124).
    pub(crate) ensemblr: crate::ensemblr::Bridge,
    /// The tools Tasks' agents start other agents with, and how they may
    /// (ADR 0326).
    pub(crate) agents: Arc<crate::agents::Hub>,
    /// The pictures being fetched for Tasks' answers now (ADR 0132).
    pub(crate) media: crate::media::Fetches,
    /// How long a Chat's Harness runs with nothing to do before it stops
    /// (ADR 0168).
    pub(crate) chat_idle: Duration,
    /// How long a call the hook holds for the user waits before the daemon
    /// refuses it.
    pub(crate) tool_gate_hold: Duration,
}

/// Every Task the daemon knows. A Task's actor starts the first time a
/// client asks for it and runs until the daemon stops.
#[derive(Debug)]
pub(crate) struct Registry {
    pub(crate) shared: Arc<Shared>,
    tasks: tokio::sync::Mutex<HashMap<TaskId, TaskHandle>>,
    /// One lock per Task, held while its actor is loaded, so a slow history
    /// holds up its own Task and no other.
    loading: Mutex<HashMap<TaskId, Arc<tokio::sync::Mutex<()>>>>,
    /// Held while a Project changes, so a change is read and written as
    /// one step.
    pub(crate) projects: tokio::sync::Mutex<()>,
    /// Held while a Task is pinned or placed in its list, from reading the
    /// other Tasks' ranks or places to recording the new ones.
    pub(crate) pins: tokio::sync::Mutex<()>,
    /// Held while an Automation changes, so a change is read and written
    /// as one step.
    pub(crate) automations: tokio::sync::Mutex<()>,
    /// One lock per Automation, held while a Run of it starts, from the check
    /// that it isn't still running to the Task having its prompt, so two
    /// Triggers that fire together never start two Runs. Other Automations
    /// don't wait on it.
    pub(crate) starting: crate::automation::StartLocks,
    /// The `claude` kept ready for the next plain Chat (ADR 0023).
    reserve: Reserve,
}

/// What a new Task is recorded with beyond its own creation.
#[derive(Debug, Default)]
pub(crate) struct Beginning {
    /// Events appended right after the Task's `Created`, in the same
    /// transaction.
    pub(crate) events: Vec<Event>,
    /// Meta set in the same transaction.
    pub(crate) meta: Vec<(String, String)>,
    /// The Run the Task is, when an Automation started it.
    pub(crate) run: Option<RunId>,
    /// The Account the Task goes to with its first message, or `None` for
    /// the Default Account (ADR 0097).
    pub(crate) account: Option<AccountChoice>,
}

/// `task` in `project`, if given, with `folders` attached and those
/// `read_only` names, its own or its Project's, read only (ADR 0093).
async fn with_folders(
    mut task: Task,
    project: Option<&Project>,
    folders: Vec<PathBuf>,
    read_only: &[PathBuf],
) -> Result<Task, Failure> {
    if let Some(project) = project {
        task = task.in_project(project.id());
    }
    for path in folders {
        task = task.with_folder(folder::resolve(&path).await?);
    }
    for marked in folder::marked_for_task(task.own_folders(), project, read_only).await? {
        task = task.with_folder_mode(marked, FolderMode::ReadOnly);
    }
    Ok(task)
}

impl Registry {
    pub(crate) fn new(shared: Shared) -> Self {
        Self {
            shared: Arc::new(shared),
            tasks: tokio::sync::Mutex::default(),
            loading: Mutex::default(),
            projects: tokio::sync::Mutex::default(),
            pins: tokio::sync::Mutex::default(),
            automations: tokio::sync::Mutex::default(),
            starting: crate::automation::StartLocks::default(),
            reserve: Reserve::off(),
        }
    }

    /// This registry keeping a `claude` ready for the next plain Chat, as
    /// `setup` says. Call it inside the runtime.
    #[must_use]
    pub(crate) fn with_warm_spare(self, setup: WarmSpareSetup) -> Self {
        let reserve = Reserve::start(Arc::clone(&self.shared), setup);
        Self { reserve, ..self }
    }

    /// Every Task, the most recently active first.
    pub(crate) async fn list(&self, archived: bool) -> Result<Vec<TaskInfo>, Failure> {
        let summaries = self
            .shared
            .store
            .read(move |reader| {
                let mut listed = Vec::new();
                for summary in reader.tasks()? {
                    if archived || !summary.archived {
                        let account = record::account::task_account(
                            reader,
                            summary.task.id(),
                            summary.task.project(),
                            summary.conversation_started,
                        )?;
                        listed.push((summary, account));
                    }
                }
                Ok(listed)
            })
            .await
            .map_err(|error| internal(&error))?;
        let infos = summaries
            .iter()
            .map(|(summary, account)| {
                record::task_info(
                    summary,
                    self.shared.status(summary.task.id()),
                    self.shared.lacks_harness(summary.task.harness()),
                    *account,
                )
            })
            .collect();
        Ok(files::with_task_places(&self.shared, infos).await)
    }

    /// Starts a new Task at `access`, in `project` if it's given and with
    /// `folders` attached. An Access level or Approval mode left `None` is
    /// the default for new Tasks: what the user set in Settings, or last
    /// chose (ADR 0032, ADR 0040). The model and thinking level are always
    /// the defaults, fitted to what the latest `claude` offers, and only on
    /// Claude Code: they name its models. `harness` left `None` is the
    /// default for new Tasks, or Claude Code where that isn't installed; one
    /// named that isn't installed is refused (ADR 0087). Grants left
    /// `None` are the default Grants its level permits; `Some`, even an
    /// empty list, are exactly those. A Grant the Harness can't use is left
    /// off when it is a default and refused when it is named. A default level
    /// this machine can't sandbox fails like an explicit one: it is never
    /// widened. `account` left `None` is the Default Account; in a Project,
    /// only the Project's is taken (ADR 0097).
    ///
    /// A plain Chat takes the `claude` started for it, with the ids and the
    /// Scratch it was started with (ADR 0023). Only a Claude Code Task does:
    /// the spare is a `claude`. Recorded or gone, the Task is no longer the
    /// spare's to guard. When the start fails the `claude` goes with it, and
    /// its Scratch, which belongs to a Task that never existed, is removed.
    pub(crate) async fn create(&self, new: NewTask) -> Result<TaskInfo, Failure> {
        let NewTask {
            access,
            approval_mode,
            project,
            folders,
            read_only,
            grants,
            harness,
            account,
        } = new;
        let harness = remembered::harness_for_new_task(&self.shared, harness).await?;
        grants::require_working(grants.as_deref().unwrap_or_default(), harness)?;
        let (access, approval_mode, grants) =
            remembered::for_new_task(&self.shared.store, access, approval_mode, grants).await?;
        let access = grants::access_with(access, &grants)?.working_on(harness);
        self.shared.require_sandbox(access.level())?;
        let (model, thinking_level) =
            remembered::model::for_new_task_on(&self.shared.store, &self.shared.offered, harness)
                .await?;
        let task = Task::new(
            TaskId::from_uuid(Uuid::now_v7()),
            SessionId::from_uuid(Uuid::new_v4()),
            access,
            approval_mode,
        )
        .with_harness(harness)
        .with_model(model)
        .with_thinking_level(thinking_level);
        let project = match project {
            Some(project) => Some(self.project(project).await?),
            None => None,
        };
        let account = remembered::account::for_new_task(
            &self.shared,
            project.as_ref().map(Project::id),
            account,
        )
        .await?;
        let beginning = || Beginning {
            account: Some(account),
            ..Beginning::default()
        };
        let task = with_folders(task, project.as_ref(), folders, &read_only).await?;
        let adoption = if harness == Harness::ClaudeCode {
            self.reserve.adopt(&task).await
        } else {
            None
        };
        let Some(Adoption {
            task: reserved,
            scratch,
            warm,
        }) = adoption
        else {
            let (info, _handle, _recorded) = self.start_task(task, beginning()).await?;
            return Ok(info);
        };
        let task = Task::new(
            reserved,
            warm.session.session_id(),
            task.access(),
            task.approval_mode(),
        )
        .with_model(task.model().cloned())
        .with_thinking_level(task.thinking_level());
        let started = self.start_task_with(task, beginning(), Some(warm)).await;
        self.reserve.adopted(reserved);
        match started {
            Ok((info, _handle, _recorded)) => Ok(info),
            Err(failure) => {
                if let Err(error) = tokio::fs::remove_dir_all(&scratch).await {
                    tracing::warn!(%error, scratch = %scratch.display(), "couldn't remove the Scratch of a Chat that wasn't saved");
                }
                Err(failure)
            }
        }
    }

    /// Records `task` as created with what `beginning` adds in the same
    /// transaction, starts its actor and tells the Task list. Its `claude`
    /// starts with the first message.
    pub(crate) async fn start_task(
        &self,
        task: Task,
        beginning: Beginning,
    ) -> Result<(TaskInfo, TaskHandle, Vec<Recorded>), Failure> {
        self.start_task_with(task, beginning, None).await
    }

    /// [`Registry::start_task`] for a Task whose `claude` already runs:
    /// its actor takes `warm` instead of starting one.
    ///
    /// The Project is checked again where no deletion can slip in. The Task
    /// goes, with its first message, to its Automation's Account for a Run, the
    /// one picked, or the Default Account, and is told as being where that put
    /// it (ADR 0097). `request` says what Task to start and `warm` holds the
    /// running `claude`. Returns the Task.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the Task can't be made.
    async fn start_task_with(
        &self,
        task: Task,
        beginning: Beginning,
        warm: Option<Warm>,
    ) -> Result<(TaskInfo, TaskHandle, Vec<Recorded>), Failure> {
        let id = task.id();
        let mut events: Vec<Event> = vec![TaskEvent::Created(task.clone()).into()];
        events.extend(beginning.events);
        let _alive = self.shared.project_deletions.read().await;
        if let Some(project) = task.project() {
            self.project(project).await?;
        }
        let mut tasks = self.tasks.lock().await;
        let account = match beginning.account {
            Some(account) => account,
            None => remembered::account::default_account(&self.shared).await?,
        };
        let recorded = self
            .shared
            .store
            .append_in(account, events, beginning.meta)
            .await
            .map_err(|error| internal(&error))?;
        let created = recorded
            .first()
            .ok_or_else(|| Failure::new(FailureKind::Internal, "The new Task wasn't saved."))?;
        let at = created.at.wall_millis();
        let place = recorded
            .iter()
            .filter_map(|recorded| recorded.event.place(recorded.at))
            .next_back()
            .unwrap_or_default();
        let conversation_started = recorded
            .iter()
            .any(|recorded| record::starts_conversation(&recorded.event));
        let info = TaskInfo {
            id,
            title: None,
            archived: false,
            pinned: None,
            place,
            project: task.project(),
            folders: record::folder_paths(task.own_folders()),
            read_only: record::folder_paths(task.read_only_marks()),
            places: files::task_places_now(&self.shared, &task),
            access: task.access().level(),
            grants: task.access().grants().iter().collect(),
            approval_mode: task.approval_mode(),
            model: task.model().map(ToString::to_string),
            thinking_level: task.thinking_level(),
            harness: task.harness(),
            harness_missing: self.shared.lacks_harness(task.harness()),
            can_change_harness: record::can_change_harness(conversation_started, false),
            account,
            can_change_account: record::account::can_change_account(
                record::can_change_harness(conversation_started, false),
                task.project().is_some(),
            ),
            status: TaskStatus::Idle,
            created: at,
            last_activity: at,
            ensemblr_projects: crate::ensemblr::link_infos(task.own_ensemblr_projects()),
        };
        let initial = Initial {
            task,
            title: None,
            archived: false,
            pinned: None,
            place,
            created: at,
            last_activity: at,
            last_entry: record::shown_id(created),
            last_at: recorded.last().map_or(created.at, |newest| newest.at),
            conversation: if conversation_started {
                Conversation::Started
            } else {
                Conversation::NotStarted
            },
            run: beginning.run,
            warm,
            allowed_for_task: BTreeSet::new(),
            agents_started: 0,
            sharing: TaskSharing::default(),
            senders: record::Senders::default(),
        };
        let handle = task::spawn(Arc::clone(&self.shared), initial);
        tasks.insert(id, handle.clone());
        self.shared.publish(&info);
        tracing::info!(task = %id, "created a task");
        Ok((info, handle, recorded))
    }

    /// The actor of `task`, started now if it hasn't been yet. An actor
    /// that ended, because its Task was deleted, is let go, and the store
    /// says whether the Task is still there.
    pub(crate) async fn task(&self, task: TaskId) -> Result<TaskHandle, Failure> {
        let _loading = self.loading(task).await;
        {
            let mut tasks = self.tasks.lock().await;
            if let Some(handle) = tasks.get(&task) {
                if !handle.has_ended() {
                    return Ok(handle.clone());
                }
                tasks.remove(&task);
            }
        }
        let initial = self
            .shared
            .store
            .read(move |reader| load(reader, task))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        let handle = task::spawn(Arc::clone(&self.shared), initial);
        self.tasks.lock().await.insert(task, handle.clone());
        Ok(handle)
    }

    /// `task`'s loading lock, once whoever loads the Task is done.
    async fn loading(&self, task: TaskId) -> tokio::sync::OwnedMutexGuard<()> {
        let gate = Arc::clone(lock(&self.loading).entry(task).or_default());
        gate.lock_owned().await
    }

    /// Deletes `task`. Its actor stops its `claude` and records the
    /// deletion, then ends. Its Scratch, with the files Claude made there,
    /// and its Claude Code session go to the trash, and so do those of
    /// `trash` that are its Outputs outside the Scratch (ADR 0051).
    ///
    /// A pass over the Scratch finishes first, and none that starts after finds
    /// the Task, so none makes the Scratch again once it is in the trash.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the Task can't be found or deleted.
    pub(crate) async fn delete_task(
        &self,
        task: TaskId,
        trash: Vec<PathBuf>,
    ) -> Result<(), Failure> {
        let handle = self.task(task).await?;
        handle.delete().reply().await?;
        self.tasks.lock().await.remove(&task);
        let _files = self.shared.files.lock_task(task).await;
        storage::trash_deleted_task(self, task, trash).await;
        files::forget_task(&self.shared, task).await;
        Ok(())
    }

    /// The Tasks the warm spare holds a Scratch for, until a Chat that
    /// took one is recorded.
    pub(crate) fn reserved_tasks(&self) -> Vec<TaskId> {
        self.reserve.reserved()
    }

    /// The actor of `task` if it runs now, or once a load of it under way
    /// ends. Unlike [`Registry::task`], it starts none.
    pub(crate) async fn running(&self, task: TaskId) -> Option<TaskHandle> {
        let _loading = self.loading(task).await;
        self.tasks
            .lock()
            .await
            .get(&task)
            .filter(|handle| !handle.has_ended())
            .cloned()
    }

    /// Tells every running Task that `project`'s Folders or name changed.
    /// Those in it start `claude` again before their next message, to pick
    /// the change up.
    pub(crate) async fn project_changed(&self, project: ProjectId) {
        for handle in self.tasks.lock().await.values() {
            handle.project_changed(project);
        }
    }

    /// Tells each running Task that `project`'s linked Ensemblr Projects
    /// went from `before` to `after`.
    pub(crate) async fn project_ensemblr_projects_changed(
        &self,
        project: ProjectId,
        before: &[EnsemblrProject],
        after: &[EnsemblrProject],
    ) {
        for handle in self.tasks.lock().await.values() {
            handle.project_ensemblr_projects_changed(project, before.to_vec(), after.to_vec());
        }
    }

    /// Tells each running Task that `project`'s `folder` went `before` to `after` (ADR 0093),
    /// or was detached with no `after`.
    pub(crate) async fn project_folder_mode_changed(
        &self,
        project: ProjectId,
        folder: &Folder,
        before: FolderMode,
        after: Option<FolderMode>,
    ) {
        for handle in self.tasks.lock().await.values() {
            handle.project_folder_mode_changed(project, folder.clone(), before, after);
        }
    }

    /// Whether each Grant can work on this machine. It never fails: what
    /// can't be found out is reported as unavailable.
    pub(crate) async fn check_grants(&self) -> Vec<GrantStatus> {
        grants::check(
            self.shared.backend.as_ref().map(CliBackend::cli),
            &self.shared.computer_use,
        )
        .await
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
        self.shared.updates.worker.stop();
        self.shared.accounts.stop();
        self.shared.sync.stop();
    }

    /// Stops every Task's `claude`, all at once, and ends their actors.
    /// The warm spare's reserve stops first, so no new spare starts while the
    /// Tasks stop. A Task still loading joins the others before they are
    /// drained.
    pub(crate) async fn stop(&self) {
        self.reserve.stop().await;
        let loading: Vec<_> = lock(&self.loading).values().cloned().collect();
        for gate in loading {
            drop(gate.lock().await);
        }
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
pub(crate) fn load(reader: &Reader, task: TaskId) -> Result<Option<Initial>, StoreError> {
    let Some(summary) = reader.task(task)? else {
        return Ok(None);
    };
    let history::Facts {
        last_entry,
        last_at,
        resume,
    } = history::facts(reader, task, summary.task.harness())?;
    Ok(Some(Initial {
        title: summary.title.as_ref().map(ToString::to_string),
        archived: summary.archived,
        pinned: summary.pinned,
        place: summary.place,
        created: summary.created.wall_millis(),
        last_activity: summary.last_activity.wall_millis(),
        task: summary.task,
        last_entry,
        last_at,
        conversation: if resume {
            Conversation::Resumable
        } else if summary.conversation_started {
            Conversation::Started
        } else {
            Conversation::NotStarted
        },
        run: None,
        warm: None,
        allowed_for_task: reader.allowed_for_task(task)?,
        agents_started: reader.agents_started(task)?,
        sharing: reader.sharing(task)?,
        senders: record::Senders::of(reader.other_accounts_machines()?),
    }))
}

/// What tells `task`'s Work files from its Outputs (ADR 0057), or `None`
/// when the history has no such Task.
pub(crate) fn roots_of(
    reader: &Reader,
    layout: &Layout,
    this: MachineId,
    task: TaskId,
) -> Result<Option<Roots>, StoreError> {
    let Some(summary) = reader.task(task)? else {
        return Ok(None);
    };
    let project = match summary.task.project() {
        Some(project) => reader.project(project)?,
        None => None,
    };
    let folders = FolderMap::of_task(reader, this, &summary.task)?;
    Ok(Some(Roots::mapped(
        layout,
        &summary.task,
        project.as_ref(),
        &folders,
    )))
}

pub(crate) fn unknown_task(task: TaskId) -> Failure {
    Failure::new(FailureKind::UnknownTask, format!("There's no Task {task}."))
}

pub(crate) fn internal(error: &StoreFailure) -> Failure {
    tracing::error!(%error, "the history store failed");
    Failure::new(
        FailureKind::Internal,
        format!("Couldn't reach this Task's history. Restart Concierge. ({error})"),
    )
}

/// Locks `mutex`, taking what it holds as it is when a panic poisoned it.
/// Returns the guard.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The longest explanation the daemon sends for a failed Claude check, in
/// characters. `claude`'s own output can be long.
const EXPLANATION_LENGTH: usize = 500;

/// How long the Outputs list waits to learn which of its files are gone.
/// A mount that stopped answering leaves every file in the list.
pub(crate) const OUTPUTS_PATIENCE: Duration = Duration::from_secs(5);

/// `error` and every cause under it, in one line a client can show, cut at
/// [`EXPLANATION_LENGTH`] characters. Returns the line.
pub(crate) fn explain(error: &dyn std::error::Error) -> String {
    let text = ensemblr_base::describe(error);
    let mut chars = text.chars();
    let shown: String = chars.by_ref().take(EXPLANATION_LENGTH).collect();
    if chars.next().is_some() {
        format!("{shown}…")
    } else {
        shown
    }
}

#[cfg(test)]
mod tests;
