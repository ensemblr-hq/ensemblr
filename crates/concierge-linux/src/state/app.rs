//! [`AppState`]: the connection to the daemon, the Task list and which Task
//! is open, shared by every window.

use std::time::Duration;

use concierge_client::{
    ClaudeStatus, Client, ClientError, TaskInfo, TaskListEvent, TaskListSubscription,
};
use concierge_core::{ApprovalMode, TaskId};
use gpui::{Context, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::status::{Connection, Notice, Tray, notices};
use crate::model::tasks::TaskList;
use crate::runtime::Io;

/// How the UI introduces itself to the daemon.
const CLIENT_NAME: &str = concat!("concierge-linux ", env!("CARGO_PKG_VERSION"));

/// How long the UI waits before trying an unreachable daemon again.
const RETRY: Duration = Duration::from_secs(2);

/// What a new Chat starts with. Ask, so nothing is written without the
/// user seeing it first.
const NEW_CHAT_APPROVAL_MODE: ApprovalMode = ApprovalMode::Ask;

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
pub(crate) struct AppState {
    io: Io,
    client: Option<Client>,
    connection: Connection,
    claude: Option<ClaudeStatus>,
    tray: Tray,
    tasks: TaskList,
    selected: Option<TaskId>,
    /// A request the user made that failed, until the next one.
    error: Option<String>,
    creating: bool,
    /// How many times the daemon has answered, counting every reconnect. A
    /// Task view that gave up follows its Task again when this moves.
    generation: u64,
    following: Option<Task<()>>,
    checking: Option<Task<()>>,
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
            tasks: TaskList::default(),
            selected: None,
            error: None,
            creating: false,
            generation: 0,
            following: None,
            checking: None,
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
            }
            ListFeed::Event(TaskListEvent::Changed(task)) => self.tasks.changed(task),
            ListFeed::Event(TaskListEvent::Disconnected) => {
                self.connection = Connection::Reconnecting;
            }
            ListFeed::Event(TaskListEvent::Resubscribed(tasks)) => {
                self.connection = Connection::Ready;
                self.generation += 1;
                self.tasks.reset(tasks);
                // The daemon may have restarted with another `claude`.
                self.check_claude(cx);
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
        let Some(client) = self.client.clone() else {
            return;
        };
        if self.creating {
            return;
        }
        self.creating = true;
        self.error = None;
        let created = self
            .io
            .run(async move { client.create_task(NEW_CHAT_APPROVAL_MODE).await });
        cx.spawn(async move |this, cx| {
            let created = created.await;
            let _gone = this.update(cx, |this, cx| {
                this.creating = false;
                match created {
                    Some(Ok(task)) => {
                        let id = task.id;
                        this.tasks.changed(task);
                        this.select(Some(id), cx);
                    }
                    Some(Err(error)) => {
                        this.error = Some(format!("Couldn't start a Chat: {error}"));
                    }
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens `task` in the Main window, or nothing.
    pub(crate) fn select(&mut self, task: Option<TaskId>, cx: &mut Context<'_, Self>) {
        if self.selected != task {
            self.selected = task;
            cx.notify();
        }
    }

    /// Records whether the tray icon is up.
    pub(crate) fn set_tray(&mut self, tray: Tray, cx: &mut Context<'_, Self>) {
        self.tray = tray;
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

    pub(crate) const fn selected(&self) -> Option<TaskId> {
        self.selected
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) const fn is_creating(&self) -> bool {
        self.creating
    }

    /// How many times the daemon has answered, reconnects included.
    pub(crate) const fn generation(&self) -> u64 {
        self.generation
    }

    /// The banners the Main window shows.
    pub(crate) fn notices(&self) -> Vec<Notice> {
        notices(&self.connection, self.claude.as_ref(), &self.tray)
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

    use concierge_client::{ClientError, TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use super::{AppState, ListFeed};
    use crate::model::status::{Connection, Remedy};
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
            approval_mode: ApprovalMode::Ask,
            status: TaskStatus::Idle,
            created: 0,
            last_activity,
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
}
