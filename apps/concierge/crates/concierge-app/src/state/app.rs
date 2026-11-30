//! [`AppState`]: the connection to the daemon, the Task list, the Projects
//! the Automations and which Task or Automation is open, shared by every
//! window.

mod accounts;
mod automations;
mod desktop;
mod detached;
mod drafts;
mod filing;
mod grants;
mod harness;
mod hotkey;
mod layout;

use self::layout::SidebarFold;
use ensemblr_lang::Msg;
mod projects;
mod reads;
mod restart;
mod selection;
mod settings;
mod setup;
mod skills;
mod supervise;

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use concierge_client::{
    ClaudeCheck, Client, ClientError, HarnessCheck, TaskInfo, TaskListEvent, TaskListSubscription,
};
use concierge_core::{Harness, ProjectId, Share, TaskId};
use gpui::{AppContext as _, AsyncApp, Context, Entity, EventEmitter, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::hotkey::HotkeyRequest;
use crate::layout::{Layout, LayoutFile};
use crate::model::automations::AutomationList;
use crate::model::draft::Drafts;
use crate::model::grants::GrantStatuses;
use crate::model::harness::NewTaskHarness;
use crate::model::placement::Accounts;
use crate::model::projects::ProjectList;
use crate::model::projects::screen::ProjectTab;
use crate::model::selection::{Selection, SettingsSection, Switch};
use crate::model::service::ServiceStart;
use crate::model::skew::Restart;
use crate::model::status::{
    Connection, Hotkey, Notice, Tray, can_return, claude_failure_notice, hotkey_notice, notices,
};
use crate::model::tasks::TaskList;
use crate::runtime::Io;
use crate::service::Supervisor;
use crate::state::folder_chooser::choose_folder;
use crate::state::task::{Refused, TaskModel};
use crate::words::{msg, tr, tr_with};

/// How the UI introduces itself to the daemon.
const CLIENT_NAME: &str = concat!("concierge-app ", env!("CARGO_PKG_VERSION"));

/// How long the UI waits before trying an unreachable daemon again.
const RETRY: Duration = Duration::from_secs(2);

/// What a request says when there is no daemon to send it to.
pub(crate) const NOT_CONNECTED: Msg = msg("app-cant-reach-concierge-in-the-background");

/// What starting a Task says when another is already being started.
pub(crate) const ALREADY_STARTING: Msg = msg("app-concierge-is-already-starting-a-task");

/// What a failure notice says: `failure`, what failed, then `error`, why.
pub(crate) fn failed(failure: &str, error: &impl std::fmt::Display) -> String {
    tr_with(
        "app-failed-try-again",
        &[
            ("failure", failure.into()),
            ("error", error.to_string().into()),
        ],
    )
}

/// What following the Task list reports.
#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "feeds are read one at a time, so boxing the event would only add an allocation \
              to every change"
)]
pub(crate) enum ListFeed {
    /// The daemon answered and the Task list subscription is open.
    Connected {
        /// The client, for every other request.
        client: Client,
        /// The Tasks as the subscription starts.
        tasks: Vec<TaskInfo>,
    },
    /// The Task list changed, or its connection dropped or came back.
    Event(TaskListEvent),
    /// The daemon can't be reached, or refused. A transient failure is
    /// tried again by itself.
    Failed(ClientError),
}

/// A Share is waiting for this Task's Composer to take it as a draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DraftWaiting(pub(crate) TaskId);

/// A message this Task couldn't send went back into its draft, after what
/// the draft held: a Composer open on the Task takes the draft up again
/// (ADR 0052).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DraftReturned(pub(crate) TaskId);

/// A Share couldn't go where it was sent, such as a new Task the daemon
/// didn't start. The app opens the Share picker with it again, so nothing
/// the user shared is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShareReturned {
    pub(crate) share: Share,
    /// Why, for the picker to say.
    pub(crate) problem: String,
}

/// The state every window shares.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags: each guards its own request or notice"
)]
pub(crate) struct AppState {
    io: Io,
    updates: Option<Entity<updates::LocalUpdates>>,
    client: Option<Client>,
    connection: Connection,
    /// What the daemon last said about `claude`, once it has.
    claude: Option<ClaudeCheck>,
    /// What the daemon last said about Codex and Pi, once it has.
    harnesses: Vec<HarnessCheck>,
    /// Why the last request about the Harnesses failed, until one succeeds.
    claude_failure: Option<String>,
    /// The Harnesses with an Install or Sign-in request on its way to the
    /// daemon.
    fixing: HashSet<Harness>,
    /// The Harnesses whose "Show details" is open.
    details_open: HashSet<Harness>,
    /// The version the daemon said it is, once it has.
    daemon_version: Option<String>,
    /// A restart of the daemon the user asked for.
    restart: Restart,
    /// Starts and restarts the daemon, once the app supervises it.
    supervisor: Option<Supervisor>,
    /// Where the app stands in starting a daemon that doesn't answer.
    service_start: ServiceStart,
    /// Starts the daemon until it answers.
    starting_daemon: Option<Task<()>>,
    tray: Tray,
    hotkey: Hotkey,
    /// Where requests for the global hotkey go, once it is set up.
    hotkey_requests: Option<UnboundedSender<HotkeyRequest>>,
    /// Why the desktop's settings for the global hotkey couldn't be opened.
    /// Settings stops offering to open them until the app starts again.
    hotkey_settings_failure: Option<String>,
    /// This process owns the D-Bus name, so a second launch reaches it.
    single_instance: bool,
    /// The user read the hotkey notice.
    hotkey_notice_hidden: bool,
    tasks: TaskList,
    projects: ProjectList,
    automations: AutomationList,
    /// Whether each Grant works on this machine.
    grant_statuses: GrantStatuses,
    /// The Task using the computer, while a Computer use session runs.
    computer_use_session: Option<TaskId>,
    selection: Option<Selection>,
    /// What was open before Settings, which closing Settings opens again.
    before_settings: Option<Selection>,
    /// The Settings section the user last looked at.
    settings_section: SettingsSection,
    /// The tab each Project's screen last showed, for this run.
    project_tabs: HashMap<ProjectId, ProjectTab>,
    /// The Projects whose rename the daemon hasn't answered yet.
    renaming_projects: HashSet<ProjectId>,
    /// The hosts a Task's proxy refused, from the notice the user last
    /// followed to Settings' Network section, for it to offer to add.
    refused_hosts: Vec<String>,
    /// The Connectors a Task's notice named, from the notice the user last
    /// followed to Settings' Connectors section, for it to point out.
    pointed_connectors: Vec<String>,
    /// The text of a `SKILL.md` the user chose to add to the Skills from an
    /// Output, until Settings' Skills section takes it as a new Skill.
    skill_draft: Option<String>,
    /// How many times the daemon said the Connectors changed, so whatever
    /// shows them asks again.
    connectors_revision: u64,
    /// What the user asked the system's apps to do, which tests read in
    /// place of the apps doing it.
    #[cfg(test)]
    desktop_asked: Vec<crate::desktop::Action>,
    /// The sidebar in a window too narrow for it; see `sidebar_shown`.
    sidebar_fold: SidebarFold,
    /// Whether the snapshots draw the app as connected; see `show_connected`.
    #[cfg(any(test, feature = "ui-snapshots"))]
    shown_connected: bool,
    /// What the snapshots resolve answers' pictures with, in place of the
    /// daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pictures_override: Option<Arc<dyn ensemblr_ui::markdown::Resolver>>,
    /// The open Automation's editor holds edits that aren't saved.
    unsaved_edits: bool,
    /// What the user asked to open while `unsaved_edits` held, until they say
    /// whether to save the edits or throw them away.
    pending_switch: Option<Switch>,
    /// The user chose to save the edits: `pending_switch` waits for the
    /// editor to say they are saved, or that the save was refused.
    saving_to_switch: bool,
    /// The edits the user saved before closing the Main window are saved:
    /// the window closes the next time it hears from the app.
    closing_main_window: bool,
    /// A request the user made that failed, until the next one.
    error: Option<String>,
    /// A Task is being created.
    creating: bool,
    /// A Chat is being created for the Quick panel. It has its own flag so
    /// the Quick panel and the Main window don't hold each other up.
    creating_detached: bool,
    /// The Folder chooser is open for a new Cowork task.
    choosing: bool,
    /// What other apps shared, by the Task whose Composer takes it into
    /// its draft once it opens (ADR 0039).
    shares: HashMap<TaskId, Share>,
    /// What each composer holds and hasn't sent (ADR 0043).
    composer_drafts: Drafts,
    /// A Share for a new Task in a Project, or a Chat, that waits for the
    /// daemon to answer before the Task is started.
    waiting_new_task: Option<(Option<ProjectId>, Share)>,
    /// How many times the daemon has answered, counting every reconnect. A
    /// Task view that gave up follows its Task again when this moves.
    generation: u64,
    following: Option<Task<()>>,
    /// Asking the daemon about `claude`.
    checking: Option<Task<()>>,
    /// Asks about `claude` every few seconds while the Setup screen shows.
    polling_setup: Option<Task<()>>,
    /// How many Main windows are open: the Setup screen shows in one, so
    /// it polls only while one is.
    main_windows: usize,
    checking_version: Option<Task<()>>,
    /// Asking the daemon whether a restart is already pending.
    checking_restart: Option<Task<()>>,
    /// A request to restart the daemon, or its unit, is under way.
    restarting: Option<Task<()>>,
    checking_grants: Option<Task<()>>,
    loading_projects: Option<Task<()>>,
    /// Which Harnesses new Tasks can run on here, and which they start on.
    new_task_harness: NewTaskHarness,
    loading_harnesses: Option<Task<()>>,
    /// Each installed Harness's models and the starred ones, for the model
    /// picker (ADR 0144).
    model_lists: crate::model::harness::ModelLists,
    starring: Option<Task<()>>,
    /// The Accounts this Machine is signed in to and the Default Account.
    accounts: Accounts,
    loading_accounts: Option<Task<()>>,
    /// How many things moved to another Account, so what lists them reads
    /// again.
    moves: u64,
    loading_automations: Option<Task<()>>,
    loading_runs: Option<Task<()>>,
    /// The Task list changed while the Runs were being read, so they are
    /// read again once that read is in.
    runs_stale: bool,
    /// How the Main window is laid out.
    layout: Layout,
    /// Where the layout is kept between runs, once restored from there.
    layout_file: Option<Arc<LayoutFile>>,
    /// How many times the user changed the layout.
    layout_changes: u64,
    /// Where an Automation's prompt is written to open in the user's own
    /// editor (ADR 0062), or `None` when there is no cache directory.
    prompt_directory: Option<PathBuf>,
}

impl EventEmitter<DraftWaiting> for AppState {}

impl EventEmitter<DraftReturned> for AppState {}

impl EventEmitter<ShareReturned> for AppState {}

impl AppState {
    /// State that hasn't reached the daemon yet; [`AppState::connect`]
    /// starts trying.
    pub(crate) fn new(io: Io) -> Self {
        Self {
            io,
            updates: None,
            client: None,
            connection: Connection::Connecting,
            claude: None,
            harnesses: Vec::new(),
            claude_failure: None,
            fixing: HashSet::new(),
            details_open: HashSet::new(),
            daemon_version: None,
            restart: Restart::None,
            supervisor: None,
            service_start: ServiceStart::Idle,
            starting_daemon: None,
            tray: Tray::Starting,
            hotkey: Hotkey::Starting,
            hotkey_requests: None,
            hotkey_settings_failure: None,
            single_instance: false,
            hotkey_notice_hidden: false,
            tasks: TaskList::default(),
            projects: ProjectList::default(),
            automations: AutomationList::default(),
            grant_statuses: GrantStatuses::default(),
            computer_use_session: None,
            selection: None,
            before_settings: None,
            settings_section: SettingsSection::default(),
            project_tabs: HashMap::new(),
            renaming_projects: HashSet::new(),
            refused_hosts: Vec::new(),
            pointed_connectors: Vec::new(),
            skill_draft: None,
            connectors_revision: 0,
            #[cfg(test)]
            desktop_asked: Vec::new(),
            sidebar_fold: SidebarFold::default(),
            #[cfg(any(test, feature = "ui-snapshots"))]
            shown_connected: false,
            #[cfg(any(test, feature = "ui-snapshots"))]
            pictures_override: None,
            unsaved_edits: false,
            pending_switch: None,
            saving_to_switch: false,
            closing_main_window: false,
            error: None,
            creating: false,
            creating_detached: false,
            choosing: false,
            shares: HashMap::new(),
            composer_drafts: Drafts::default(),
            waiting_new_task: None,
            generation: 0,
            following: None,
            checking: None,
            polling_setup: None,
            main_windows: 0,
            checking_version: None,
            checking_restart: None,
            restarting: None,
            checking_grants: None,
            loading_projects: None,
            new_task_harness: NewTaskHarness::default(),
            loading_harnesses: None,
            model_lists: crate::model::harness::ModelLists::default(),
            starring: None,
            accounts: Accounts::default(),
            loading_accounts: None,
            moves: 0,
            loading_automations: None,
            loading_runs: None,
            runs_stale: false,
            layout: Layout::default(),
            layout_file: None,
            layout_changes: 0,
            prompt_directory: None,
        }
    }

    /// Reaches the daemon and follows its Task list, trying again while it
    /// isn't running. Calling it again starts over.
    pub(crate) fn connect(&mut self, cx: &mut Context<'_, Self>) {
        if self.connection != Connection::Ready {
            self.connection = Connection::Connecting;
        }
        self.tend_daemon(cx);
        let mut feed = self.io.forward(follow_task_list);
        self.following = Some(cx.spawn(async move |this, cx| {
            while let Some(message) = feed.recv().await {
                if this
                    .update(cx, |this, cx| this.receive(message, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
        cx.notify();
    }

    /// Takes in what following the Task list reported.
    pub(crate) fn receive(&mut self, feed: ListFeed, cx: &mut Context<'_, Self>) {
        match feed {
            ListFeed::Connected { client, tasks } => {
                tracing::info!(socket = %client.socket().display(), "connected to the daemon");
                self.client = Some(client);
                self.connection = Connection::Ready;
                self.generation += 1;
                self.tasks.reset(tasks);
                self.daemon_changed(cx);
                self.follow_updates(cx);
                self.recheck_setup(cx);
                self.check_grants(cx);
                self.load_projects(cx);
                self.load_harnesses(cx);
                self.load_accounts(cx);
                self.load_automations(cx);
                self.place_shares(cx);
                self.refresh_open_runs(cx);
            }
            ListFeed::Event(TaskListEvent::Changed(task)) => {
                // The Task list reports Tasks only: a Project made somewhere
                // else shows up with its first Task.
                let unknown = self.needs_project_load(&task);
                let new = self.tasks.get(task.id).is_none();
                let id = task.id;
                self.tasks.changed(task);
                if unknown {
                    self.load_projects(cx);
                }
                // A Run is a Task, so a Run starting or ending shows up here.
                self.refresh_runs_for(id, new, cx);
            }
            ListFeed::Event(TaskListEvent::Deleted(id)) => {
                self.tasks.deleted(id);
                // An archived Task can come back; a deleted one can't.
                self.composer_drafts.forget(id);
                // A Run stays in the history, as "Task deleted".
                self.refresh_runs_for(id, false, cx);
                // The window shows the welcome in its place.
                if self.selection == Some(Selection::Task(id)) {
                    self.open(None, cx);
                }
            }
            // Whatever shows Connectors follows this and asks again.
            ListFeed::Event(TaskListEvent::ConnectorsChanged) => {
                self.connectors_revision += 1;
            }
            // Another Machine changed them: read them again, as after a
            // change made here.
            ListFeed::Event(TaskListEvent::ProjectsChanged) => self.load_projects(cx),
            ListFeed::Event(TaskListEvent::AutomationsChanged) => self.load_automations(cx),
            ListFeed::Event(TaskListEvent::Disconnected) => {
                self.connection = Connection::Reconnecting;
                self.disconnect_updates(cx);
            }
            ListFeed::Event(TaskListEvent::Resubscribed(tasks)) => {
                self.connection = Connection::Ready;
                self.generation += 1;
                self.tasks.reset(tasks);
                // Tasks deleted while it was away take their drafts along.
                let tasks = &self.tasks;
                self.composer_drafts
                    .keep_tasks(|id| tasks.get(id).is_some());
                // The daemon may have restarted with another build and
                // another `claude`.
                self.daemon_changed(cx);
                self.follow_updates(cx);
                self.recheck_setup(cx);
                self.check_grants(cx);
                self.load_projects(cx);
                self.load_harnesses(cx);
                self.load_accounts(cx);
                self.load_automations(cx);
                self.place_shares(cx);
                // The Runs shown may have missed some while it was away.
                self.refresh_open_runs(cx);
            }
            ListFeed::Failed(error) => {
                tracing::warn!(%error, "couldn't reach the daemon");
                self.connection = Connection::failed(&error);
                self.disconnect_updates(cx);
            }
        }
        self.tend_daemon(cx);
        cx.notify();
    }

    /// Starts a new Chat and opens it.
    pub(crate) fn new_chat(&mut self, cx: &mut Context<'_, Self>) {
        if self.is_busy() {
            return;
        }
        self.start_task(tr("app-couldnt-start-a-chat"), None, Vec::new(), cx);
    }

    /// Asks for a Folder, then starts a Cowork task in it and opens it.
    pub(crate) fn new_cowork_task(&mut self, cx: &mut Context<'_, Self>) {
        if self.client.is_none()
            || self.is_busy()
            || self.refuse_new_work(cx)
            || self.refuse_while_setting_up(cx)
        {
            return;
        }
        self.choosing = true;
        let chosen = choose_folder(cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            let _gone = this.update(cx, |this, cx| {
                this.choosing = false;
                match chosen {
                    Ok(Some(folder)) => {
                        this.start_task(
                            tr("app-couldnt-start-a-cowork-task"),
                            None,
                            vec![folder],
                            cx,
                        );
                    }
                    Ok(None) => {}
                    Err(error) => this.report(error, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Starts a Task in `project` and opens it.
    pub(crate) fn new_project_task(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        if self.is_busy() {
            return;
        }
        self.start_task(
            tr("app-couldnt-start-a-task"),
            Some(project),
            Vec::new(),
            cx,
        );
    }

    /// Creates a Task and opens it. Reports it when one is already being
    /// created, or a Computer use session holds back new Tasks.
    fn start_task(
        &mut self,
        failure: &'static str,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.refuse_new_work(cx) || self.refuse_while_setting_up(cx) {
            return;
        }
        if self.creating {
            self.report(ALREADY_STARTING.to_string(), cx);
            return;
        }
        self.creating = true;
        let harness = self.new_task_harness.chosen();
        self.request(
            failure,
            move |client| async move {
                client
                    .create_task_on(harness, None, None, project, folders, None)
                    .await
            },
            |this, task, cx| {
                let id = task.id;
                this.tasks.changed(task);
                this.select(Some(id), cx);
            },
            |this| this.creating = false,
            cx,
        );
    }

    /// Runs `call` with the client on the runtime, then `done` here with
    /// what it answered. A failure lands in the error notice after
    /// `failure`. `settled` runs either way.
    fn request<T, F>(
        &mut self,
        failure: &'static str,
        call: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T, &mut Context<'_, Self>) + 'static,
        settled: impl FnOnce(&mut Self) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let Some(client) = self.client.clone() else {
            settled(self);
            self.report(NOT_CONNECTED.to_string(), cx);
            return;
        };
        self.error = None;
        let finished = self.io.run(call(client));
        cx.spawn(async move |this, cx| {
            let finished = finished.await;
            let _gone = this.update(cx, |this, cx| {
                settled(this);
                match finished {
                    Some(Ok(answer)) => done(this, answer, cx),
                    Some(Err(error)) => this.report(failed(failure, &error), cx),
                    // The runtime is shutting down with the app.
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Shows `message` in the Main window's error notice until the user
    /// dismisses it or makes another request.
    pub(crate) fn report(&mut self, message: String, cx: &mut Context<'_, Self>) {
        tracing::warn!(%message, "a request failed");
        self.error = Some(message);
        cx.notify();
    }

    /// Records whether the tray icon is up.
    pub(crate) fn set_tray(&mut self, tray: Tray, cx: &mut Context<'_, Self>) {
        self.tray = tray;
        cx.notify();
    }

    /// Records whether a second launch reaches this process over D-Bus.
    pub(crate) fn set_single_instance(&mut self, owned: bool, cx: &mut Context<'_, Self>) {
        self.single_instance = owned;
        cx.notify();
    }

    /// Whether the user can get back to the app after the last window
    /// closes.
    pub(crate) const fn can_return(&self) -> bool {
        can_return(&self.tray, &self.hotkey, self.single_instance)
    }

    /// Stops showing the hotkey notice until the app starts again.
    pub(crate) fn hide_hotkey_notice(&mut self, cx: &mut Context<'_, Self>) {
        self.hotkey_notice_hidden = true;
        cx.notify();
    }

    /// Forgets the last failed request once the user has seen it.
    pub(crate) fn dismiss_error(&mut self, cx: &mut Context<'_, Self>) {
        self.error = None;
        cx.notify();
    }

    /// The runtime requests run on.
    pub(crate) const fn io(&self) -> &Io {
        &self.io
    }

    /// The client, once the daemon answered.
    pub(crate) const fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    /// Whether the app has a daemon to ask: the views enable what needs one.
    pub(crate) fn connected(&self) -> bool {
        self.client.is_some() || self.shown_connected()
    }

    /// Whether the snapshots asked to draw the app as connected.
    #[cfg(any(test, feature = "ui-snapshots"))]
    fn shown_connected(&self) -> bool {
        self.shown_connected
    }

    #[cfg(not(any(test, feature = "ui-snapshots")))]
    #[expect(clippy::unused_self, reason = "the snapshots' twin reads a field")]
    const fn shown_connected(&self) -> bool {
        false
    }

    /// Draws the app as connected though it has no daemon, for the
    /// snapshots: the views enable what a connected app does, and nothing
    /// is asked of a daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_connected(&mut self) {
        self.shown_connected = true;
    }

    /// Resolves answers' pictures with `resolver`, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn override_pictures(&mut self, resolver: Arc<dyn ensemblr_ui::markdown::Resolver>) {
        self.pictures_override = Some(resolver);
    }

    /// The snapshots' resolver of answers' pictures, when they set one.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn pictures_override(
        &self,
    ) -> Option<&Arc<dyn ensemblr_ui::markdown::Resolver>> {
        self.pictures_override.as_ref()
    }

    pub(crate) const fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) const fn tray(&self) -> &Tray {
        &self.tray
    }

    pub(crate) const fn tasks(&self) -> &TaskList {
        &self.tasks
    }

    pub(crate) const fn projects(&self) -> &ProjectList {
        &self.projects
    }

    /// The open Task, if what's open is a Task.
    pub(crate) const fn selected(&self) -> Option<TaskId> {
        match self.selection {
            Some(Selection::Task(task)) => Some(task),
            Some(
                Selection::Project(_)
                | Selection::Automation(_)
                | Selection::NewAutomation(_)
                | Selection::Settings(_),
            )
            | None => None,
        }
    }

    /// What the content pane shows.
    pub(crate) const fn selection(&self) -> Option<Selection> {
        self.selection
    }

    pub(crate) const fn automations(&self) -> &AutomationList {
        &self.automations
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) const fn is_creating(&self) -> bool {
        self.creating
    }

    /// Whether a Chat is being created for the Quick panel.
    #[cfg(test)]
    pub(crate) const fn is_creating_detached(&self) -> bool {
        self.creating_detached
    }

    /// Whether a new Task is being set up: its Folder chosen, or the Task
    /// created. Starting another waits for it.
    pub(crate) const fn is_busy(&self) -> bool {
        self.creating || self.choosing
    }

    /// Whether the controls that start a Task are greyed out: one is being
    /// set up, or a Computer use session holds new Tasks back.
    pub(crate) const fn start_blocked(&self) -> bool {
        self.is_busy() || self.new_work_held_back()
    }

    /// How many times the daemon has answered, reconnects included.
    pub(crate) const fn generation(&self) -> u64 {
        self.generation
    }

    /// How many times the daemon said the Connectors changed.
    pub(crate) const fn connectors_revision(&self) -> u64 {
        self.connectors_revision
    }

    /// The banners the Main window shows.
    pub(crate) fn notices(&self) -> Vec<Notice> {
        let mut shown = notices(
            &self.connection,
            self.supervisor.as_ref().map(|_| &self.service_start),
            self.claude.as_ref(),
            &self.harnesses,
            &self.tray,
            self.can_return(),
        );
        if self.connection == Connection::Ready {
            shown.extend(self.claude_failure.as_deref().map(claude_failure_notice));
            shown.extend(self.skew_notice());
        }
        if !self.hotkey_notice_hidden {
            shown.extend(hotkey_notice(&self.hotkey));
        }
        shown
    }
}

/// Sends `question` with its `attachments` to `chat`, which nobody is
/// watching. The request goes out at once, on the runtime, so the answer is
/// waiting in the Chat the next time the user opens it.
fn ask_unwatched(
    app: &Entity<AppState>,
    chat: TaskId,
    question: &str,
    attachments: Vec<PathBuf>,
    cx: &mut AsyncApp,
) {
    cx.update(|cx| {
        let model = cx.new(|cx| TaskModel::new(chat, app.clone(), cx));
        let went = model.update(cx, |model, cx| {
            model.send(
                question.to_owned(),
                attachments.clone(),
                Refused::BackToDraft,
                cx,
            )
        });
        // Refused before it went, as while another Task uses the computer:
        // the question waits in the new Chat's box, as a daemon refusal's
        // does (ADR 0043).
        if !went {
            app.update(cx, |app, cx| {
                app.add_back_to_draft(chat, question, attachments, cx);
            });
        }
    });
}

/// Connects, then follows the Task list until nobody listens. While the
/// daemon isn't running it tries again every [`RETRY`].
async fn follow_task_list(sender: UnboundedSender<ListFeed>) {
    // Waiting on the daemon is cancel safe, so stop the moment nobody
    // listens rather than at the next thing to send.
    tokio::select! {
        () = sender.closed() => {}
        () = pump_task_list(&sender) => {}
    }
}

async fn pump_task_list(sender: &UnboundedSender<ListFeed>) {
    let (client, mut subscription) = loop {
        match subscribe().await {
            Ok(connected) => break connected,
            Err(error) => {
                let retry = Connection::failed(&error).retries();
                if sender.send(ListFeed::Failed(error)).is_err() || !retry {
                    return;
                }
                tokio::time::sleep(RETRY).await;
            }
        }
    };
    let connected = ListFeed::Connected {
        client,
        tasks: subscription.tasks().to_vec(),
    };
    if sender.send(connected).is_err() {
        return;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(event) => ListFeed::Event(event),
            Err(error) => {
                let _gone = sender.send(ListFeed::Failed(error));
                return;
            }
        };
        if sender.send(feed).is_err() {
            return;
        }
    }
}

async fn subscribe() -> Result<(Client, TaskListSubscription), ClientError> {
    let client = Client::connect_default(CLIENT_NAME).await?;
    let subscription = client.subscribe_task_list().await?;
    Ok((client, subscription))
}

#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod tests;

pub(crate) mod updates;
