//! Every Task the daemon knows, and the clients watching the Task list.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use concierge_core::{
    AccessLevel, AccountChoice, Folder, FolderMode, Harness, MachineId, Project, ProjectId, RunId,
    SessionId, Task, TaskId,
};
use concierge_event::{Event, Recorded, TaskEvent};
use concierge_protocol::{
    Failure, FailureKind, GrantStatus, NewTask, OutputInfo, RequestId, TaskInfo, TaskStatus, Update,
};
use concierge_store::{Reader, StoreError, TaskSharing, Thing};
use ensemblr_claude::CliBackend;
use ensemblr_codex::CodexBackend;
use ensemblr_harness::Session as _;
use ensemblr_pi::PiBackend;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::account::Accounts;
use crate::admission::{Admissions, Admitted};
use crate::automation::{Clock, TriggerBoard};
use crate::claude_setup::ClaudeSetup;
use crate::computer_use::Broker;
use crate::config::{ClaudeSearch, WarmSpareSetup};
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
use crate::spare::{Adoption, Reserve};
use crate::storage;
use crate::store::{StoreFailure, StoreHandle};
use crate::sync::Hub;
use crate::sync::files::{self, FileSync, FolderMap, Listing};
use crate::sync::machine_name;
use crate::task::outputs::Roots;
use crate::task::{self, Conversation, Initial, Sandboxing, TaskHandle, Warm, record};

mod history;

/// What every Task's actor shares.
pub(crate) struct Shared {
    pub(crate) store: StoreHandle,
    /// Runs `claude`, or `None` when it couldn't be found.
    pub(crate) backend: Option<CliBackend>,
    /// Runs `codex app-server`, or `None` when the daemon found no `codex`
    /// (ADR 0087).
    pub(crate) codex: Option<CodexBackend>,
    /// Runs `pi --mode rpc`, or `None` when the daemon found no `pi`
    /// (ADR 0089).
    pub(crate) pi: Option<PiBackend>,
    /// Looking for a `claude` the daemon started without, and the sign-in
    /// it started (ADR 0050).
    pub(crate) claude_setup: ClaudeSetup,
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
    /// Subscribers to the Task list.
    list: Mutex<Vec<Subscriber>>,
    /// The status of every Task that isn't idle and has been published, but
    /// those at work on another Machine. A Task not in it is idle, or at work
    /// elsewhere; see [`Shared::status`].
    statuses: Mutex<HashMap<TaskId, TaskStatus>>,
    /// Whether the daemon still takes new turns and Runs, and those it is
    /// taking in now. Closed once it starts stopping.
    pub(crate) admissions: Admissions,
    /// The restart a client asked for, if any.
    pub(crate) restart: Restart,
    /// The models and slash commands the latest `claude` offered.
    pub(crate) offered: Offered,
    /// The models the latest `codex` offered (ADR 0087).
    pub(crate) codex_offered: Offered,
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
    /// The pictures being fetched for Tasks' answers now (ADR 0132).
    pub(crate) media: crate::media::Fetches,
}

impl Shared {
    pub(crate) fn new(
        store: StoreHandle,
        backend: Option<CliBackend>,
        layout: Layout,
        notifier: Arc<dyn Notifier>,
        sandboxing: Sandboxing,
        webhook_port: u16,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let offered = Offered::cached(store.clone(), options::CACHE_KEY);
        let codex_offered = Offered::cached(store.clone(), options::CODEX_CACHE_KEY);
        let pi_offered = Offered::cached(store.clone(), options::PI_CACHE_KEY);
        let accounts = Accounts::load(layout.accounts(), store.clone());
        Self {
            store,
            backend,
            codex: None,
            pi: None,
            claude_setup: ClaudeSetup::default(),
            layout,
            notifier,
            sandboxing,
            webhook_port,
            clock,
            triggers: TriggerBoard::default(),
            computer_use: Arc::new(Broker::unavailable()),
            process: Process::default(),
            terminal_client: None,
            list: Mutex::default(),
            statuses: Mutex::default(),
            admissions: Admissions::default(),
            restart: Restart::new(),
            offered,
            codex_offered,
            pi_offered,
            project_deletions: tokio::sync::RwLock::default(),
            defaults: tokio::sync::Mutex::default(),
            network_settings: tokio::sync::Mutex::default(),
            storage: tokio::sync::Mutex::default(),
            connectors: tokio::sync::Mutex::default(),
            probes: CatalogProbes::default(),
            accounts,
            sync: Hub::default(),
            files: FileSync::default(),
            skills: crate::skills::Written::default(),
            moves: crate::sync::Moves::default(),
            ensemblr: crate::ensemblr::Bridge::default(),
            media: crate::media::Fetches::default(),
        }
    }

    /// This reading Ensemblr's control file at `file`, if it is given.
    #[must_use]
    pub(crate) fn with_ensemblr(self, file: Option<PathBuf>, renewal: Option<Duration>) -> Self {
        let ensemblr = crate::ensemblr::Bridge::load(file, &self.store, renewal);
        Self { ensemblr, ..self }
    }

    /// This probing Claude Code's MCP servers for the catalog when
    /// `enabled` (ADR 0056).
    #[must_use]
    pub(crate) fn with_catalog_probes(self, enabled: bool) -> Self {
        Self {
            probes: CatalogProbes::new(enabled),
            ..self
        }
    }

    /// This renewing the lease on a turn every `every`, if that is given.
    #[must_use]
    pub(crate) fn with_turn_renewal(self, every: Option<Duration>) -> Self {
        Self {
            sync: self.sync.with_renewal(every),
            ..self
        }
    }

    /// This having the messages held for another Machine's turn ask the
    /// server again every `every`, if that is given.
    #[must_use]
    pub(crate) fn with_held_retry(self, every: Option<Duration>) -> Self {
        Self {
            sync: self.sync.with_held_retry(every),
            ..self
        }
    }

    /// This with `broker` holding every Task's Computer use.
    #[must_use]
    pub(crate) fn with_computer_use(self, broker: Arc<Broker>) -> Self {
        Self {
            computer_use: broker,
            ..self
        }
    }

    /// This running Codex Tasks on `codex`, when there is one.
    #[must_use]
    pub(crate) fn with_codex(self, codex: Option<CodexBackend>) -> Self {
        Self { codex, ..self }
    }

    /// This running Pi Tasks on `pi`, when there is one.
    #[must_use]
    pub(crate) fn with_pi(self, pi: Option<PiBackend>) -> Self {
        Self { pi, ..self }
    }

    /// This with a `claude` it started without looked for as `search` says.
    #[must_use]
    pub(crate) fn with_claude_search(self, search: ClaudeSearch) -> Self {
        Self {
            claude_setup: ClaudeSetup::new(search),
            ..self
        }
    }

    /// This with `process` telling the diagnostics about the daemon's own
    /// process.
    #[must_use]
    pub(crate) fn with_process(self, process: Process) -> Self {
        Self { process, ..self }
    }

    /// This with Tasks at Full access told to run the terminal client as
    /// `command`.
    #[must_use]
    pub(crate) fn with_terminal_client(self, command: Option<PathBuf>) -> Self {
        Self {
            terminal_client: command,
            ..self
        }
    }

    /// Whether the daemon is stopping, so what waits is about to be
    /// withdrawn rather than worth a notification.
    pub(crate) fn is_stopping(&self) -> bool {
        self.admissions.is_closed()
    }

    /// Lets a turn or a Run in, until its Task shows as working; refused
    /// once the daemon stops or restarts.
    pub(crate) fn admit(&self) -> Result<Admitted, Failure> {
        self.admissions.admit().ok_or_else(|| {
            Failure::new(
                FailureKind::Internal,
                "Concierge is restarting. Send it again in a moment.",
            )
        })
    }

    /// Tells the Task list's subscribers that `task` changed.
    pub(crate) fn publish(&self, task: &TaskInfo) {
        {
            let mut statuses = lock(&self.statuses);
            // An idle Task is the default, and a Task at work on another
            // Machine is read from the turns the sync engine knows of, so
            // neither stays in the map once it changes.
            if matches!(task.status, TaskStatus::Idle | TaskStatus::Elsewhere { .. }) {
                statuses.remove(&task.id);
            } else {
                statuses.insert(task.id, task.status.clone());
            }
        }
        lock(&self.list)
            .retain(|subscriber| subscriber.send(Update::TaskChanged { task: task.clone() }));
    }

    /// Tells the Task list's subscribers that the Connectors, or what a
    /// scope says about them, changed (ADR 0056).
    pub(crate) fn publish_connectors(&self) {
        lock(&self.list).retain(|subscriber| subscriber.send(Update::ConnectorsChanged));
    }

    /// Tells the Task list's subscribers that another Machine changed the
    /// Projects (ADR 0073).
    pub(crate) fn publish_projects(&self) {
        lock(&self.list).retain(|subscriber| subscriber.send(Update::ProjectsChanged));
    }

    /// Tells the Task list's subscribers that another Machine changed the
    /// Automations or their Runs (ADR 0073).
    pub(crate) fn publish_automations(&self) {
        lock(&self.list).retain(|subscriber| subscriber.send(Update::AutomationsChanged));
    }

    /// Tells the Task list's subscribers that `task` was deleted.
    pub(crate) fn publish_deleted(&self, task: TaskId) {
        lock(&self.statuses).remove(&task);
        lock(&self.list).retain(|subscriber| subscriber.send(Update::TaskDeleted { task }));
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

    /// How many Tasks are working or waiting for the user's answer: what a
    /// restart that waits waits for.
    pub(crate) fn busy_tasks(&self) -> usize {
        lock(&self.statuses)
            .values()
            .filter(|status| status.is_busy())
            .count()
    }

    /// What `task` is doing: what its actor says, or else, when another
    /// Machine runs a turn in it, that (ADR 0077), or else nothing.
    pub(crate) fn status(&self, task: TaskId) -> TaskStatus {
        let known = lock(&self.statuses).get(&task).cloned();
        known.unwrap_or_else(|| self.elsewhere(task).unwrap_or(TaskStatus::Idle))
    }

    /// `task` at work on another Machine, when one runs a turn in it: that
    /// Machine's name and, when it is another Account's, that Account's
    /// address (ADR 0066).
    pub(crate) fn elsewhere(&self, task: TaskId) -> Option<TaskStatus> {
        let (account, holder) = self.sync.holder(task)?;
        let me = self
            .accounts
            .get(account)
            .map(|account| account.email().clone());
        let by = holder
            .email
            .filter(|email| Some(email) != me.as_ref())
            .map(|email| email.as_str().to_owned());
        Some(TaskStatus::Elsewhere {
            machine: holder.name,
            by,
        })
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
    /// Held while a Task is pinned or placed in its list, from reading the
    /// other Tasks' ranks or places to recording the new ones.
    pub(crate) pins: tokio::sync::Mutex<()>,
    /// Held while an Automation changes, so a change is read and written
    /// as one step.
    pub(crate) automations: tokio::sync::Mutex<()>,
    /// Held while a Run starts, from the check that its Automation isn't
    /// still running to the Task having its prompt, so two Triggers that
    /// fire together never start two Runs.
    pub(crate) starting: tokio::sync::Mutex<()>,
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
            projects: tokio::sync::Mutex::default(),
            pins: tokio::sync::Mutex::default(),
            automations: tokio::sync::Mutex::default(),
            starting: tokio::sync::Mutex::default(),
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
    /// empty list, are exactly those. A default level this machine can't
    /// sandbox fails like an explicit one: it is never widened. `account`
    /// left `None` is the Default Account; in a Project, only the
    /// Project's is taken (ADR 0097).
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
        let harness = remembered::harness_for_new_task(
            &self.shared.store,
            harness,
            &self.shared.installed_harnesses(),
        )
        .await?;
        let (access, approval_mode, grants) =
            remembered::for_new_task(&self.shared.store, access, approval_mode, grants).await?;
        let access = grants::access_with(access, &grants)?;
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
        // A plain Chat takes the `claude` started for it, with the ids and
        // the Scratch it was started with (ADR 0023). Only a Claude Code
        // Task: the spare is a `claude`.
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
        // Recorded or gone: either way no longer the spare's to guard.
        self.reserve.adopted(reserved);
        match started {
            Ok((info, _handle, _recorded)) => Ok(info),
            Err(failure) => {
                // The `claude` went with the failed start; its Scratch
                // belongs to a Task that never existed.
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
    async fn start_task_with(
        &self,
        task: Task,
        beginning: Beginning,
        warm: Option<Warm>,
    ) -> Result<(TaskInfo, TaskHandle, Vec<Recorded>), Failure> {
        let id = task.id();
        let mut events: Vec<Event> = vec![TaskEvent::Created(task.clone()).into()];
        events.extend(beginning.events);
        // Its Project, checked again where no deletion can slip in.
        let _alive = self.shared.project_deletions.read().await;
        if let Some(project) = task.project() {
            self.project(project).await?;
        }
        let mut tasks = self.tasks.lock().await;
        // Where it goes with its first message: its Automation's Account
        // for a Run, the one picked, or the Default Account (ADR 0097).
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
        // The first message, when the Task starts with one, places it.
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
            grants: record::grant_list(task.access().grants()),
            approval_mode: task.approval_mode(),
            model: task.model().map(ToString::to_string),
            thinking_level: task.thinking_level(),
            harness: task.harness(),
            harness_missing: self.shared.lacks_harness(task.harness()),
            can_change_harness: record::can_change_harness(conversation_started, false),
            // Where `append_in` put it, or where its first message takes it.
            account,
            can_change_account: record::account::can_change_account(
                record::can_change_harness(conversation_started, false),
                task.project().is_some(),
            ),
            status: TaskStatus::Idle,
            created: at,
            last_activity: at,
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
        let mut tasks = self.tasks.lock().await;
        if let Some(handle) = tasks.get(&task) {
            if !handle.has_ended() {
                return Ok(handle.clone());
            }
            tasks.remove(&task);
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

    /// Deletes `task`. Its actor stops its `claude` and records the
    /// deletion, then ends. Its Scratch, with the files Claude made there,
    /// and its Claude Code session go to the trash, and so do those of
    /// `trash` that are its Outputs outside the Scratch (ADR 0051).
    pub(crate) async fn delete_task(
        &self,
        task: TaskId,
        trash: Vec<PathBuf>,
    ) -> Result<(), Failure> {
        let handle = self.task(task).await?;
        handle.delete().reply().await?;
        self.tasks.lock().await.remove(&task);
        // Files half of phase 19: a pass over the Scratch finishes first, and
        // none that starts after finds the Task, so none makes the Scratch
        // again once it is in the trash.
        let _files = self.shared.files.lock_task(task).await;
        storage::trash_deleted_task(self, task, trash).await;
        files::forget_task(&self.shared, task).await;
        // Its answers' pictures, fetched for it and fetched again if ever
        // needed: a cache, removed outright rather than to the trash.
        let cache = self.shared.layout.media_cache(task);
        if let Err(error) = tokio::fs::remove_dir_all(&cache).await
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, path = %cache.display(), "couldn't remove a deleted Task's picture cache");
        }
        Ok(())
    }

    /// The Tasks the warm spare holds a Scratch for, until a Chat that
    /// took one is recorded.
    pub(crate) fn reserved_tasks(&self) -> Vec<TaskId> {
        self.reserve.reserved()
    }

    /// The files `task` created or changed that are still there, by path,
    /// each marked as an Output or a Work file (ADR 0057).
    pub(crate) async fn outputs(&self, task: TaskId) -> Result<Vec<OutputInfo>, Failure> {
        let layout = self.shared.layout.clone();
        let this = self.shared.store.stream_of(&Thing::Task(task));
        let listing = self
            .shared
            .store
            .read(move |reader| Listing::read(reader, &layout, this, task))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
        // A file deleted since leaves the list (ADR 0057). One on another
        // Machine only, which can't be looked for here, stays (ADR 0076).
        let paths = listing.to_look_for();
        let looked = tokio::task::spawn_blocking(move || {
            paths
                .into_iter()
                .filter(|path| std::fs::symlink_metadata(path).is_err())
                .collect::<HashSet<PathBuf>>()
        });
        let gone = tokio::time::timeout(OUTPUTS_PATIENCE, looked)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        Ok(listing.infos(&gone, |machine| machine_name(&self.shared, machine)))
    }

    /// The actor of `task` if it runs now. Unlike [`Registry::task`], it
    /// starts none.
    pub(crate) async fn running(&self, task: TaskId) -> Option<TaskHandle> {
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

    /// Tells each running Task that `project`'s `folder` went `before` to `after` (ADR 0093).
    pub(crate) async fn project_folder_mode_changed(
        &self,
        project: ProjectId,
        folder: &Folder,
        before: FolderMode,
        after: FolderMode,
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
        self.shared.admissions.close();
        self.shared.accounts.stop();
        self.shared.sync.stop();
    }

    /// Stops every Task's `claude`, all at once, and ends their actors.
    pub(crate) async fn stop(&self) {
        // First, so no new spare starts while the Tasks stop.
        self.reserve.stop().await;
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

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The longest explanation the daemon sends for a failed Claude check, in
/// characters. `claude`'s own output can be long.
const EXPLANATION_LENGTH: usize = 500;

/// How long the Outputs list waits to learn which of its files are gone.
/// A mount that stopped answering leaves every file in the list.
pub(crate) const OUTPUTS_PATIENCE: Duration = Duration::from_secs(5);

/// `error` and every cause under it, in one line a client can show.
pub(crate) fn explain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(source) = cause {
        text.push_str(": ");
        text.push_str(&source.to_string());
        cause = source.source();
    }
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
