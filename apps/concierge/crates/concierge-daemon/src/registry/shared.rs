//! State shared by the Task actors and daemon services.

use super::{
    AccessLevel, Accounts, Admitted, Arc, Broker, CatalogProbes, ClaudeSetup, CliBackend, Clock,
    Failure, FailureKind, FileSync, HashSet, Hub, Layout, Listing, Mutex, Notifier,
    OUTPUTS_PATIENCE, Offered, OutputInfo, PathBuf, Process, Restart, Sandboxing, SetupFixes,
    Shared, StoreHandle, TaskId, TaskInfo, TaskStatus, Thing, TriggerBoard, Update, fmt, internal,
    lock, machine_name, options, unknown_task,
};
use ensemblr_socket::tasks::Tasks;

impl Shared {
    /// Builds Task registry state for the store, Harness, places, notifications, sandbox and clock.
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
        let muse_offered = Offered::cached(store.clone(), options::MUSE_CACHE_KEY);
        let tasks = Tasks::default();
        let accounts = Accounts::load(layout.accounts(), store.clone(), tasks.clone());
        let ensemblr =
            crate::ensemblr::Bridge::load(crate::ensemblr::EnsemblrPlaces::default(), &store, None);
        let agents = crate::agents::Hub::new(crate::remembered::agent_settings(&store));
        Self {
            agents: Arc::new(agents),
            updates: crate::updates::LocalUpdates::load(layout.data()),
            store,
            backend,
            codex: None,
            muse: None,
            pi: None,
            claude_setup: ClaudeSetup::default(),
            setup_fixes: SetupFixes::default(),
            layout,
            notifier,
            sandboxing,
            webhook_port,
            clock,
            triggers: TriggerBoard::default(),
            computer_use: Arc::new(Broker::unavailable()),
            process: Process::default(),
            terminal_client: None,
            login_path: None,
            list: Mutex::default(),
            statuses: Mutex::default(),
            held_work: Mutex::default(),
            restart: Restart::new(),
            offered,
            codex_offered,
            pi_offered,
            muse_offered,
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
            tasks,
            ensemblr,
            media: crate::media::Fetches::default(),
            chat_idle: crate::config::CHAT_IDLE,
            tool_gate_hold: ensemblr_harness::TOOL_GATE_HOLD,
        }
    }

    /// Builds [`Shared`] for a test, with no Harness, no sandbox, no
    /// notifications and the system clock.
    ///
    /// `store`, `layout` and `socket_directory` are where its data lives,
    /// `unavailable` is why there is no sandbox and `webhook_port` is where
    /// its webhooks listen. Returns the state.
    #[cfg(test)]
    pub(crate) fn for_tests(
        store: StoreHandle,
        layout: Layout,
        socket_directory: PathBuf,
        unavailable: &str,
        webhook_port: u16,
    ) -> Self {
        Self::new(
            store,
            None,
            layout,
            Arc::new(crate::notify::SilentNotifier),
            Sandboxing {
                sandbox: Err(ensemblr_sandbox::Unavailable {
                    reason: unavailable.to_owned(),
                    fix: String::new(),
                }),
                settings: None,
                socket_directory,
            },
            webhook_port,
            Arc::new(crate::automation::SystemClock),
        )
    }

    /// Whether the daemon is stopping, so what waits is about to be
    /// withdrawn rather than worth a notification.
    pub(crate) fn is_stopping(&self) -> bool {
        self.updates.worker.is_stopping()
    }

    /// Lets a turn or a Run in, until its Task shows as working; refused
    /// once the daemon stops or restarts.
    pub(crate) fn admit(&self) -> Result<Admitted, Failure> {
        self.updates.worker.admit().ok_or_else(|| {
            Failure::new(
                FailureKind::Internal,
                "Concierge is restarting. Send it again in a moment.",
            )
        })
    }

    /// Tells subscribers that `task` changed. Idle is the default and the
    /// Sync engine supplies other Machines’ status, so neither is cached here.
    pub(crate) fn publish(&self, task: &TaskInfo) {
        {
            let mut statuses = lock(&self.statuses);
            if matches!(task.status, TaskStatus::Idle | TaskStatus::Elsewhere { .. }) {
                statuses.remove(&task.id);
            } else {
                statuses.insert(task.id, task.status.clone());
            }
        }
        self.tell(|| Update::TaskChanged { task: task.clone() });
    }

    /// Sends each of the Task list's subscribers an update made by `update`,
    /// and forgets the ones it can't be queued for.
    fn tell(&self, update: impl Fn() -> Update) {
        lock(&self.list).retain(|subscriber| {
            subscriber.send(update()) == ensemblr_socket::server::Delivery::Sent
        });
    }

    /// Tells the Task list's subscribers that the Connectors, or what a
    /// scope says about them, changed (ADR 0056).
    pub(crate) fn publish_connectors(&self) {
        self.tell(|| Update::ConnectorsChanged);
    }

    /// Tells the Task list's subscribers that another Machine changed the
    /// Projects (ADR 0073).
    pub(crate) fn publish_projects(&self) {
        self.tell(|| Update::ProjectsChanged);
    }

    /// Tells the Task list's subscribers that another Machine changed the
    /// Automations or their Runs (ADR 0073).
    pub(crate) fn publish_automations(&self) {
        self.tell(|| Update::AutomationsChanged);
    }

    /// Tells the Task list's subscribers that the models a Harness offers
    /// changed (ADR 0327).
    pub(crate) fn publish_models(&self) {
        self.tell(|| Update::ModelsChanged);
    }

    /// Tells the Task list's subscribers that `task` was deleted.
    pub(crate) fn publish_deleted(&self, task: TaskId) {
        lock(&self.statuses).remove(&task);
        self.set_held_work(task, false);
        self.tell(|| Update::TaskDeleted { task });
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

    /// Records whether `task` has acknowledged messages waiting in memory.
    pub(crate) fn set_held_work(&self, task: TaskId, held: bool) {
        let mut work = lock(&self.held_work);
        if held {
            work.insert(task);
        } else {
            work.remove(&task);
        }
    }

    /// Counts Tasks with a running turn, a user's answer due, or a held message.
    pub(crate) fn busy_tasks(&self) -> usize {
        let statuses = lock(&self.statuses);
        let held = lock(&self.held_work);
        held.len()
            + statuses
                .iter()
                .filter(|(task, status)| status.is_busy() && !held.contains(task))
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

    /// The files `task` created or changed that are still there, by path,
    /// each marked as an Output or a Work file (ADR 0057). Drops locally
    /// deleted outputs and keeps outputs on other Machines. Returns them.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the store can't be read or the Task isn't known.
    pub(crate) async fn outputs(&self, task: TaskId) -> Result<Vec<OutputInfo>, Failure> {
        let layout = self.layout.clone();
        let this = self.store.stream_of(&Thing::Task(task));
        let listing = self
            .store
            .read(move |reader| Listing::read(reader, &layout, this, task))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?;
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
        Ok(listing.infos(&gone, |machine| machine_name(self, machine)))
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
