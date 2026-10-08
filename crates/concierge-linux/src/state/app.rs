//! [`AppState`]: the connection to the daemon, the Task list, the Projects
//! the Automations and which Task or Automation is open, shared by every
//! window.

mod automations;
mod projects;

use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use concierge_client::{
    ClaudeStatus, Client, ClientError, TaskInfo, TaskListEvent, TaskListSubscription,
};
use concierge_core::{ApprovalMode, AutomationId, ProjectId, TaskId};
use gpui::{Context, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::automations::AutomationList;
use crate::model::projects::ProjectList;
use crate::model::selection::Selection;
use crate::model::status::{Connection, Hotkey, Notice, Tray, hotkey_notice, notices};
use crate::model::tasks::TaskList;
use crate::runtime::Io;
use crate::state::folder_chooser::choose_folder;

/// How the UI introduces itself to the daemon.
const CLIENT_NAME: &str = concat!("concierge-linux ", env!("CARGO_PKG_VERSION"));

/// How long the UI waits before trying an unreachable daemon again.
const RETRY: Duration = Duration::from_secs(2);

/// What a new Task starts with. Ask, so nothing is written without the
/// user seeing it first.
const NEW_TASK_APPROVAL_MODE: ApprovalMode = ApprovalMode::Ask;

/// What a request says when there is no daemon to send it to.
pub(crate) const NOT_CONNECTED: &str = "Concierge isn't connected to its daemon.";

/// What starting a Task says when another is already being started.
const ALREADY_STARTING: &str = "Concierge is already starting a Task.";

/// What following the Task list reports.
#[derive(Debug)]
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

/// The state every window shares.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags: each guards its own request or notice"
)]
pub(crate) struct AppState {
    io: Io,
    client: Option<Client>,
    connection: Connection,
    claude: Option<ClaudeStatus>,
    tray: Tray,
    hotkey: Hotkey,
    /// The user read the hotkey notice.
    hotkey_notice_hidden: bool,
    tasks: TaskList,
    projects: ProjectList,
    automations: AutomationList,
    selection: Option<Selection>,
    /// A request the user made that failed, until the next one.
    error: Option<String>,
    /// A Task is being created.
    creating: bool,
    /// A Chat is being created for the Quick panel. It has its own flag so
    /// the Quick panel and the Main window don't hold each other up.
    creating_detached: bool,
    /// The Folder chooser is open for a new Cowork task.
    choosing: bool,
    /// How many times the daemon has answered, counting every reconnect. A
    /// Task view that gave up follows its Task again when this moves.
    generation: u64,
    following: Option<Task<()>>,
    checking: Option<Task<()>>,
    loading_projects: Option<Task<()>>,
    loading_automations: Option<Task<()>>,
    loading_runs: Option<Task<()>>,
    /// The Task list changed while the Runs were being read, so they are
    /// read again once that read is in.
    runs_stale: bool,
}

impl AppState {
    /// State that hasn't reached the daemon yet; [`AppState::connect`]
    /// starts trying.
    pub(crate) fn new(io: Io) -> Self {
        Self {
            io,
            client: None,
            connection: Connection::Connecting,
            claude: None,
            tray: Tray::Starting,
            hotkey: Hotkey::Starting,
            hotkey_notice_hidden: false,
            tasks: TaskList::default(),
            projects: ProjectList::default(),
            automations: AutomationList::default(),
            selection: None,
            error: None,
            creating: false,
            creating_detached: false,
            choosing: false,
            generation: 0,
            following: None,
            checking: None,
            loading_projects: None,
            loading_automations: None,
            loading_runs: None,
            runs_stale: false,
        }
    }

    /// Reaches the daemon and follows its Task list, trying again while it
    /// isn't running. Calling it again starts over.
    pub(crate) fn connect(&mut self, cx: &mut Context<'_, Self>) {
        if self.connection != Connection::Ready {
            self.connection = Connection::Connecting;
        }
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
                self.check_claude(cx);
                self.load_projects(cx);
                self.load_automations(cx);
            }
            ListFeed::Event(TaskListEvent::Changed(task)) => {
                // The Task list reports Tasks only: a Project made somewhere
                // else shows up with its first Task.
                let unknown = self.needs_project_load(&task);
                self.tasks.changed(task);
                if unknown {
                    self.load_projects(cx);
                }
                // A Run is a Task, so a Run starting or ending shows up here.
                self.refresh_open_runs(cx);
            }
            ListFeed::Event(TaskListEvent::Disconnected) => {
                self.connection = Connection::Reconnecting;
            }
            ListFeed::Event(TaskListEvent::Resubscribed(tasks)) => {
                self.connection = Connection::Ready;
                self.generation += 1;
                self.tasks.reset(tasks);
                // The daemon may have restarted with another `claude`.
                self.check_claude(cx);
                self.load_projects(cx);
                self.load_automations(cx);
            }
            ListFeed::Failed(error) => {
                tracing::warn!(%error, "couldn't reach the daemon");
                self.connection = Connection::failed(&error);
            }
        }
        cx.notify();
    }

    /// Asks the daemon again whether `claude` can run Tasks.
    pub(crate) fn check_claude(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let checked = self.io.run(async move { client.check_claude().await });
        self.checking = Some(cx.spawn(async move |this, cx| {
            let status = match checked.await {
                Some(Ok(status)) => status,
                Some(Err(error)) => ClaudeStatus::Unknown {
                    message: error.to_string(),
                },
                None => return,
            };
            // The state is gone when the app is quitting.
            let _gone = this.update(cx, |this, cx| {
                this.claude = Some(status);
                cx.notify();
            });
        }));
    }

    /// Starts a new Chat and opens it.
    pub(crate) fn new_chat(&mut self, cx: &mut Context<'_, Self>) {
        if self.is_busy() {
            return;
        }
        self.start_task("Couldn't start a Chat", None, Vec::new(), cx);
    }

    /// Asks for a Folder, then starts a Cowork task in it and opens it.
    pub(crate) fn new_cowork_task(&mut self, cx: &mut Context<'_, Self>) {
        if self.client.is_none() || self.is_busy() {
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
                        this.start_task("Couldn't start a Cowork task", None, vec![folder], cx);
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
        self.start_task("Couldn't start a Task", Some(project), Vec::new(), cx);
    }

    /// Creates a Task and opens it. Reports it when one is already being
    /// created.
    fn start_task(
        &mut self,
        failure: &'static str,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.creating {
            self.report(ALREADY_STARTING.to_owned(), cx);
            return;
        }
        self.creating = true;
        self.request(
            failure,
            move |client| async move {
                client
                    .create_task_with(NEW_TASK_APPROVAL_MODE, project, folders)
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

    /// Creates a Chat without opening it, for the Quick panel. The Task
    /// resolves to its id, or to what to tell the user; the Main window's
    /// error notice stays out of it.
    pub(crate) fn create_chat_detached(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<TaskId, String>> {
        let Some(client) = self.client.clone() else {
            return Task::ready(Err(NOT_CONNECTED.to_owned()));
        };
        if self.creating_detached {
            return Task::ready(Err(ALREADY_STARTING.to_owned()));
        }
        self.creating_detached = true;
        let created = self.io.run(async move {
            client
                .create_task_with(NEW_TASK_APPROVAL_MODE, None, Vec::new())
                .await
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let created = created.await;
            this.update(cx, |this, cx| {
                this.creating_detached = false;
                cx.notify();
                match created {
                    Some(Ok(task)) => {
                        let id = task.id;
                        this.tasks.changed(task);
                        Ok(id)
                    }
                    Some(Err(error)) => Err(format!("Couldn't start a Chat: {error}")),
                    None => Err(NOT_CONNECTED.to_owned()),
                }
            })
            .unwrap_or_else(|_gone| Err(NOT_CONNECTED.to_owned()))
        })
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
            self.report(NOT_CONNECTED.to_owned(), cx);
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
                    Some(Err(error)) => this.report(format!("{failure}: {error}"), cx),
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

    /// Opens `task` in the Main window, or nothing.
    pub(crate) fn select(&mut self, task: Option<TaskId>, cx: &mut Context<'_, Self>) {
        self.set_selection(task.map(Selection::Task), cx);
    }

    /// Opens `automation`'s editor and Run history in the Main window.
    pub(crate) fn select_automation(
        &mut self,
        automation: AutomationId,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_selection(Some(Selection::Automation(automation)), cx);
        self.load_runs(automation, cx);
    }

    /// Opens the editor for an Automation that isn't saved yet.
    pub(crate) fn start_new_automation(&mut self, cx: &mut Context<'_, Self>) {
        self.set_selection(Some(Selection::NewAutomation), cx);
    }

    fn set_selection(&mut self, selection: Option<Selection>, cx: &mut Context<'_, Self>) {
        if self.selection != selection {
            self.selection = selection;
            cx.notify();
        }
    }

    /// Records whether the tray icon is up.
    pub(crate) fn set_tray(&mut self, tray: Tray, cx: &mut Context<'_, Self>) {
        self.tray = tray;
        cx.notify();
    }

    /// Records whether the global hotkey is bound.
    pub(crate) fn set_hotkey(&mut self, hotkey: Hotkey, cx: &mut Context<'_, Self>) {
        self.hotkey = hotkey;
        cx.notify();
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
            Some(Selection::Automation(_) | Selection::NewAutomation) | None => None,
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

    /// How many times the daemon has answered, reconnects included.
    pub(crate) const fn generation(&self) -> u64 {
        self.generation
    }

    /// The banners the Main window shows.
    pub(crate) fn notices(&self) -> Vec<Notice> {
        let mut shown = notices(&self.connection, self.claude.as_ref(), &self.tray);
        if !self.hotkey_notice_hidden {
            shown.extend(hotkey_notice(&self.hotkey));
        }
        shown
    }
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
mod tests {
    use std::cell::Cell;
    use std::io;
    use std::path::PathBuf;
    use std::rc::Rc;

    use concierge_client::{ClientError, ProjectInfo, TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, Name, ProjectId, TaskId};
    use gpui::{AppContext as _, Entity, Task, TestAppContext};
    use tokio::runtime::Runtime;

    use super::{AppState, ListFeed, NOT_CONNECTED};
    use crate::model::status::{Connection, Hotkey, Remedy};
    use crate::runtime::{self, Io};

    fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        (cx.new(|_| AppState::new(io)), runtime)
    }

    fn task(n: u8, last_activity: u64) -> TaskInfo {
        TaskInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
                .parse::<TaskId>()
                .unwrap(),
            title: Some(format!("Task {n}")),
            archived: false,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            status: TaskStatus::Idle,
            created: 0,
            last_activity,
        }
    }

    fn project(n: u8, name: &str) -> ProjectInfo {
        ProjectInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
                .parse::<ProjectId>()
                .unwrap(),
            name: name.to_owned(),
            folders: Vec::new(),
        }
    }

    fn sidebar(app: &Entity<AppState>, cx: &TestAppContext) -> Vec<Option<String>> {
        app.read_with(cx, |app, _| {
            app.tasks()
                .unarchived()
                .map(|task| task.title.clone())
                .collect()
        })
    }

    #[gpui::test]
    fn a_daemon_that_isnt_running_offers_to_try_again(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Failed(ClientError::Unreachable {
                    socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
                    source: io::Error::from(io::ErrorKind::ConnectionRefused),
                }),
                cx,
            );
        });

        app.read_with(cx, |app, _| {
            assert!(matches!(app.connection(), Connection::Unreachable { .. }));
            assert_eq!(app.notices()[0].remedy, Some(Remedy::Reconnect));
            assert!(app.client().is_none());
        });
    }

    #[gpui::test]
    fn a_dropped_connection_reconnects_and_keeps_the_open_task(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let open = task(1, 10).id;
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1, 10)])),
                cx,
            );
            app.select(Some(open), cx);
            app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx);
        });
        app.read_with(cx, |app, _| {
            assert_eq!(*app.connection(), Connection::Reconnecting);
        });

        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1, 10), task(2, 20)])),
                cx,
            );
        });

        app.read_with(cx, |app, _| {
            assert_eq!(*app.connection(), Connection::Ready);
            assert_eq!(app.selected(), Some(open));
        });
        assert_eq!(
            sidebar(&app, cx),
            [Some("Task 2".to_owned()), Some("Task 1".to_owned())]
        );
    }

    #[gpui::test]
    fn a_task_that_changes_moves_up_the_sidebar_and_redraws_it(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1, 10), task(2, 20)])),
                cx,
            );
        });
        let redraws = Rc::new(Cell::new(0));
        let counted = Rc::clone(&redraws);
        let _observing =
            cx.update(|cx| cx.observe(&app, move |_, _| counted.set(counted.get() + 1)));

        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Changed(task(1, 30))), cx);
        });

        assert_eq!(redraws.get(), 1);
        assert_eq!(
            sidebar(&app, cx),
            [Some("Task 1".to_owned()), Some("Task 2".to_owned())]
        );
    }

    #[gpui::test]
    fn a_new_chat_needs_the_daemon(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        app.update(cx, AppState::new_chat);

        app.read_with(cx, |app, _| {
            assert!(!app.is_creating());
            assert_eq!(app.selected(), None);
        });
    }

    #[gpui::test]
    fn a_detached_chat_needs_the_daemon_and_leaves_the_main_window_alone(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        let created = app.update(cx, AppState::create_chat_detached);
        let created = cx.foreground_executor().block_test(created);

        assert_eq!(created, Err(NOT_CONNECTED.to_owned()));
        app.read_with(cx, |app, _| {
            assert!(!app.is_creating_detached());
            assert_eq!(app.selected(), None);
            assert_eq!(app.error(), None);
        });
    }

    #[gpui::test]
    fn a_hidden_hotkey_notice_stays_hidden(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let hotkey_notice = |app: &AppState| {
            app.notices()
                .iter()
                .any(|notice| notice.remedy == Some(Remedy::HideHotkeyNotice))
        };

        app.update(cx, |app, cx| {
            app.set_hotkey(
                Hotkey::Unavailable {
                    reason: "no portal".to_owned(),
                },
                cx,
            );
        });
        app.read_with(cx, |app, _| assert!(hotkey_notice(app)));

        app.update(cx, AppState::hide_hotkey_notice);
        app.read_with(cx, |app, _| assert!(!hotkey_notice(app)));
    }

    #[gpui::test]
    fn creating_a_project_without_the_daemon_says_so(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        app.update(cx, |app, cx| {
            app.create_project(Name::new("Taxes").unwrap(), cx);
        });

        app.read_with(cx, |app, _| {
            assert_eq!(app.error(), Some(NOT_CONNECTED));
            assert_eq!(app.projects().iter().count(), 0);
        });
    }

    #[gpui::test]
    fn a_new_cowork_task_needs_the_daemon_before_asking_for_a_folder(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        app.update(cx, AppState::new_cowork_task);
        cx.run_until_parked();

        app.read_with(cx, |app, _| {
            assert!(!app.is_creating());
            assert_eq!(app.selected(), None);
        });
        assert!(!cx.did_prompt_for_paths());
    }

    #[gpui::test]
    fn a_new_task_in_a_project_needs_the_daemon(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let taxes = project(1, "Taxes");

        app.update(cx, |app, cx| app.new_project_task(taxes.id, cx));

        app.read_with(cx, |app, _| {
            assert_eq!(app.error(), Some(NOT_CONNECTED));
            assert!(!app.is_creating());
            assert_eq!(app.selected(), None);
        });
    }

    #[gpui::test]
    fn a_task_in_an_unknown_project_asks_for_one_project_read_not_one_per_update(
        cx: &mut TestAppContext,
    ) {
        let (app, _runtime) = app(cx);
        let in_taxes = TaskInfo {
            project: Some(project(1, "Taxes").id),
            ..task(1, 10)
        };

        // No daemon answers here, so a read can't really start: this checks
        // the decision to start one.
        app.update(cx, |app, _| {
            assert!(app.needs_project_load(&in_taxes));
            assert!(!app.needs_project_load(&task(2, 20)));

            app.loading_projects = Some(Task::ready(()));
            assert!(!app.needs_project_load(&in_taxes));

            app.loading_projects = None;
            app.projects.reset(vec![project(1, "Taxes")]);
            assert!(!app.needs_project_load(&in_taxes));
        });
    }

    #[gpui::test]
    fn a_new_chat_waits_for_the_folder_chooser_and_the_task_being_created(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        app.update(cx, |app, cx| {
            app.choosing = true;
            app.new_chat(cx);
            app.new_project_task(project(1, "Taxes").id, cx);
            app.creating = true;
            app.choosing = false;
            app.new_chat(cx);
        });

        app.read_with(cx, |app, _| {
            assert!(app.is_busy());
            assert_eq!(app.error(), None);
        });
    }

    #[gpui::test]
    fn a_task_started_while_another_is_being_created_says_so(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        app.update(cx, |app, cx| {
            app.creating = true;
            app.start_task("Couldn't start a Chat", None, Vec::new(), cx);
        });

        app.read_with(cx, |app, _| {
            assert_eq!(app.error(), Some("Concierge is already starting a Task."));
        });
    }
}
