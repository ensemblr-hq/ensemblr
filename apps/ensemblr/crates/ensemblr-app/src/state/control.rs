//! The control layer's subscriptions (phase 12, Builder B): the
//! confirmations agents' calls wait on, followed through this computer's
//! daemon for as long as the app runs and through every other Ready
//! Environment's while it is Ready (phase 19), and the focus requests agents
//! broadcast, handed on as [`Focus`] events for the window to act on. Each
//! answer goes back through the daemon that asked. It decides nothing: which confirmation shows where
//! is `model::control`'s, what a focus request brings forward
//! `ui::control`'s.

use std::collections::BTreeMap;
use std::time::Duration;

use ensemblr_client::{
    Client, ClientError, ControlEvent, ControlFeed, FocusTarget, PendingConfirmation, WorkOnIssue,
};
use ensemblr_core::control::ConfirmationId;
use ensemblr_core::{EnvironmentId, WorkspaceId};
use gpui::{App, Context, Entity, EventEmitter, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::state::app::AppState;

/// An agent asked the app to bring something forward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Focus {
    /// Its Workspace.
    pub(crate) workspace: WorkspaceId,
    /// What.
    pub(crate) target: FocusTarget,
}

/// Where a feed comes from: `None` is this computer's daemon, which is
/// followed for as long as the app runs; another Environment is followed
/// while it is Ready.
type Source = Option<EnvironmentId>;

/// The confirmations waiting and the user's answers on their way.
pub(crate) struct Confirmations {
    /// Every source's confirmations, joined, for the views.
    pending: Vec<PendingConfirmation>,
    /// Each source's own, as its feed last said.
    by_source: BTreeMap<Source, Vec<PendingConfirmation>>,
    /// The confirmation an answer is on its way for: one at a time, until
    /// the daemon says it no longer waits.
    answering: Option<ConfirmationId>,
    /// The last answer didn't reach the daemon.
    failed: bool,
    app: Option<Entity<AppState>>,
    /// The feed followed for each source.
    follows: BTreeMap<Source, Task<()>>,
    sending: Option<Task<()>>,
    /// Every answer given, for the tests.
    #[cfg(test)]
    sent: Vec<(ConfirmationId, bool)>,
    watch: Option<Subscription>,
}

impl EventEmitter<Focus> for Confirmations {}

/// Linear's Work on issue, as the daemon sent it (phase 26).
impl EventEmitter<WorkOnIssue> for Confirmations {}

impl Confirmations {
    fn empty() -> Self {
        Self {
            pending: Vec::new(),
            by_source: BTreeMap::new(),
            answering: None,
            failed: false,
            app: None,
            follows: BTreeMap::new(),
            sending: None,
            #[cfg(test)]
            sent: Vec::new(),
            watch: None,
        }
    }

    /// The app's confirmations, following nothing until [`Self::start`]:
    /// the views read them through this, with or without a daemon.
    pub(crate) fn of(cx: &mut App) -> Entity<Self> {
        crate::state::shared::of(cx, Self::empty)
    }

    /// The app's confirmations, if anything made them.
    pub(crate) fn get(cx: &App) -> Option<Entity<Self>> {
        crate::state::shared::get(cx)
    }

    /// Follows the control subscription once `app` has a client; the
    /// client's feed reconnects by itself after that.
    pub(crate) fn start(app: &Entity<AppState>, cx: &mut App) -> Entity<Self> {
        let confirmations = Self::of(cx);
        confirmations.update(cx, |this, cx| {
            this.app = Some(app.clone());
            this.watch = Some(cx.observe(app, |this: &mut Self, app, cx| this.follow(&app, cx)));
            this.follow(app, cx);
        });
        confirmations
    }

    /// The app's confirmations holding `pending` and following nothing: the
    /// snapshots' way to show them with no daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn showing(pending: Vec<PendingConfirmation>, cx: &mut App) -> Entity<Self> {
        let confirmations = Self::of(cx);
        confirmations.update(cx, |this, cx| {
            this.pending = pending;
            cx.notify();
        });
        confirmations
    }

    /// Every confirmation waiting, oldest first.
    pub(crate) fn pending(&self) -> &[PendingConfirmation] {
        &self.pending
    }

    /// Whether an answer is on its way.
    pub(crate) const fn answering(&self) -> bool {
        self.answering.is_some()
    }

    /// Whether the last answer didn't reach the daemon.
    pub(crate) const fn failed(&self) -> bool {
        self.failed
    }

    /// Every answer given, for the tests.
    #[cfg(test)]
    pub(crate) fn sent(&self) -> &[(ConfirmationId, bool)] {
        &self.sent
    }

    /// Follows this computer's daemon once it has a client, and every other
    /// Ready Environment's; an Environment that stopped being Ready takes its
    /// feed and its confirmations with it, and a new feed starts on its next
    /// client.
    fn follow(&mut self, app: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        let (sources, io) = {
            let app = app.read(cx);
            let own = app.environments.own_key();
            let others = app
                .ready_clients()
                .into_iter()
                .filter(|(env, _)| *env != own)
                .map(|(env, client)| (Some(env), client));
            let sources: Vec<(Source, Client)> = app
                .client()
                .map(|client| (None, client.clone()))
                .into_iter()
                .chain(others)
                .collect();
            (sources, app.io().cloned())
        };
        let gone: Vec<Source> = self
            .follows
            .keys()
            .filter(|source| source.is_some() && !sources.iter().any(|(s, _)| s == *source))
            .copied()
            .collect();
        for source in gone {
            self.follows.remove(&source);
            self.receive_from(source, ControlEvent::Disconnected, cx);
        }
        let Some(io) = io else {
            return;
        };
        for (source, client) in sources {
            if self.follows.contains_key(&source) {
                continue;
            }
            let mut feed = io.forward(move |sender| follow_control(client, sender));
            let task = cx.spawn(async move |this, cx| {
                while let Some(event) = feed.recv().await {
                    let taken = this.update(cx, |this, cx| this.receive_from(source, event, cx));
                    if taken.is_err() {
                        return;
                    }
                }
                // The feed ended: what it held no longer waits here.
                let _gone = this.update(cx, |this, cx| {
                    this.receive_from(source, ControlEvent::Disconnected, cx);
                });
            });
            self.follows.insert(source, task);
        }
    }

    /// Takes one event of this computer's feed, as the tests hand them in.
    #[cfg(test)]
    pub(crate) fn receive(&mut self, event: ControlEvent, cx: &mut Context<'_, Self>) {
        self.receive_from(None, event, cx);
    }

    /// Takes one event of `source`'s feed: the one entry point every change
    /// goes through, so the views, the tests and the snapshots see the same.
    ///
    /// `source` is the feed the event came from, `event` the event, `cx` the
    /// entity's context. Linear's Work on issue is emitted only from this
    /// computer's feed: another Environment's daemon opened a Workspace this
    /// window must not select or raise. Returns nothing.
    fn receive_from(&mut self, source: Source, event: ControlEvent, cx: &mut Context<'_, Self>) {
        let held = match event {
            ControlEvent::Confirmations(pending) | ControlEvent::Resubscribed(pending) => pending,
            ControlEvent::Disconnected => {
                if source.is_some() {
                    self.show_notifications(source, Vec::new(), cx);
                }
                Vec::new()
            }
            ControlEvent::WorkOnIssue(update) => {
                if source.is_none() {
                    cx.emit(update);
                }
                return;
            }
            ControlEvent::Notifications(all) => {
                self.show_notifications(source, all, cx);
                return;
            }
            ControlEvent::Focus { workspace, target } => {
                cx.emit(Focus { workspace, target });
                return;
            }
        };
        if held.is_empty() {
            self.by_source.remove(&source);
        } else {
            self.by_source.insert(source, held);
        }
        let pending: Vec<PendingConfirmation> =
            self.by_source.values().flatten().cloned().collect();
        if self
            .answering
            .is_some_and(|id| !pending.iter().any(|held| held.id == id))
        {
            self.answering = None;
            self.failed = false;
            cx.notify();
        }
        if pending != self.pending {
            self.pending = pending;
            cx.notify();
        }
    }

    /// Hands `source`'s daemon's whole unread notification list to the
    /// app's state: initial, after every change, and on reconnect. Another
    /// Environment's list is dropped when its feed ends, since a daemon the
    /// app can't reach can't be asked to clear anything; this computer's stays
    /// until its next list.
    fn show_notifications(
        &mut self,
        source: Source,
        all: Vec<ensemblr_client::ConciergeNotification>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(app) = self.app.clone() else {
            return;
        };
        let all: Vec<_> = all
            .into_iter()
            .map(|wire| crate::model::notifications::Notification::from_wire(source, wire))
            .collect();
        app.update(cx, |app, cx| app.notifications_reset(source, all, cx));
    }

    /// The client of the daemon that holds `confirmation`.
    fn client_holding(&self, confirmation: ConfirmationId, cx: &App) -> Option<Client> {
        let app = self.app.as_ref()?.read(cx);
        let source = self
            .by_source
            .iter()
            .find(|(_, held)| held.iter().any(|held| held.id == confirmation))
            .and_then(|(source, _)| *source);
        match source {
            None => app.client().cloned(),
            Some(env) => app.client_for(env).cloned(),
        }
    }

    /// Answers `confirmation`, unless an answer is already on its way.
    pub(crate) fn answer(
        &mut self,
        confirmation: ConfirmationId,
        approve: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.answering.is_some() {
            return;
        }
        self.answering = Some(confirmation);
        self.failed = false;
        #[cfg(test)]
        self.sent.push((confirmation, approve));
        let io = self.app.as_ref().and_then(|app| app.read(cx).io().cloned());
        if let (Some(client), Some(io)) = (self.client_holding(confirmation, cx), io) {
            let running =
                io.run(async move { client.answer_confirmation(confirmation, approve).await });
            self.sending = Some(cx.spawn(async move |this, cx| {
                let outcome = running.await;
                let _gone = this.update(cx, |this, cx| {
                    this.answered(outcome.as_ref(), cx);
                });
            }));
        }
        cx.notify();
    }

    /// The answer's outcome: on a failure the confirmation still waits, and
    /// the card offers it again.
    fn answered(&mut self, outcome: Option<&Result<(), ClientError>>, cx: &mut Context<'_, Self>) {
        self.sending = None;
        if !matches!(outcome, Some(Ok(()))) {
            if let Some(Err(error)) = outcome {
                tracing::warn!(%error, "the daemon refused the confirmation's answer");
            }
            self.answering = None;
            self.failed = true;
        }
        cx.notify();
    }
}

/// Follows the control subscription until nobody listens; dropping the
/// feed then ends it at the daemon too.
async fn follow_control(client: Client, sender: UnboundedSender<ControlEvent>) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, &sender) => {}
    }
}

/// Opens the subscription, trying again while the connection is only down
/// (a pause that doubles, up to 30 s); `None` on an error that won't pass.
async fn subscribe(client: &Client) -> Option<ControlFeed> {
    let mut pause = Duration::from_millis(500);
    loop {
        match client.subscribe_control().await {
            Ok(feed) => return Some(feed),
            Err(error) if error.is_transient() => {
                tracing::debug!(%error, ?pause, "the control layer is out of reach; trying again");
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(Duration::from_secs(30));
            }
            Err(error) => {
                tracing::warn!(%error, "the control layer can't be followed");
                return None;
            }
        }
    }
}

/// Hands on every event: the unread notifications and the confirmations
/// waiting at the start, then each
/// change and focus request.
async fn pump(client: &Client, sender: &UnboundedSender<ControlEvent>) {
    let Some(mut feed) = subscribe(client).await else {
        return;
    };
    if sender
        .send(ControlEvent::Notifications(feed.notifications().to_vec()))
        .is_err()
        || sender
            .send(ControlEvent::Confirmations(feed.pending().to_vec()))
            .is_err()
    {
        return;
    }
    loop {
        let event = match feed.next().await {
            Ok(event) => event,
            Err(error) => {
                tracing::warn!(%error, "the control layer stopped");
                return;
            }
        };
        if sender.send(event).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Read as _, Write as _};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::mpsc as std_mpsc;
    use std::time::Duration;

    use ensemblr_client::{
        Client, ConfirmationKind, ControlEvent, PROTOCOL_VERSION, PendingConfirmation,
    };
    use ensemblr_core::control::ConfirmationId;
    use ensemblr_core::{EnvironmentId, WorkspaceId};
    use gpui::{AppContext as _, TestAppContext};
    use serde_json::{Value, json};

    use super::Confirmations;

    fn pending(n: u128) -> PendingConfirmation {
        PendingConfirmation {
            id: ConfirmationId::from_uuid(uuid::Uuid::from_u128(n)),
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(n)),
            session: None,
            kind: ConfirmationKind::ControlWrite {
                op: "setWorkspaceStatus".to_owned(),
            },
        }
    }

    #[gpui::test]
    fn another_environments_confirmations_wait_beside_this_computers(cx: &mut TestAppContext) {
        let studio = Some(EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)));
        let confirmations = cx.new(|_| Confirmations::empty());
        let held = |cx: &mut TestAppContext| {
            confirmations.read_with(cx, |held, _| {
                held.pending()
                    .iter()
                    .map(|held| held.id)
                    .collect::<Vec<_>>()
            })
        };

        confirmations.update(cx, |held, cx| {
            held.receive_from(studio, ControlEvent::Confirmations(vec![pending(7)]), cx);
            held.receive(ControlEvent::Confirmations(vec![pending(1)]), cx);
        });
        assert_eq!(held(cx), [pending(1).id, pending(7).id]);

        confirmations.update(cx, |held, cx| {
            held.receive_from(studio, ControlEvent::Disconnected, cx);
        });
        assert_eq!(held(cx), [pending(1).id], "studio's left with its daemon");
    }

    #[gpui::test]
    fn another_environments_work_on_issue_is_not_taken_up_by_this_window(cx: &mut TestAppContext) {
        let studio = Some(EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)));
        let opened = ensemblr_client::WorkOnIssue::Opened {
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(9)),
            seed: true,
        };
        let confirmations = cx.new(|_| Confirmations::empty());
        let taken = std::rc::Rc::new(std::cell::Cell::new(0_usize));
        let _watch = cx.update(|cx| {
            let taken = taken.clone();
            cx.subscribe(
                &confirmations,
                move |_, _: &ensemblr_client::WorkOnIssue, _| taken.set(taken.get() + 1),
            )
        });

        confirmations.update(cx, |held, cx| {
            held.receive_from(studio, ControlEvent::WorkOnIssue(opened.clone()), cx);
        });
        assert_eq!(taken.get(), 0, "studio's Workspace isn't this computer's");

        confirmations.update(cx, |held, cx| {
            held.receive(ControlEvent::WorkOnIssue(opened), cx);
        });
        assert_eq!(taken.get(), 1, "this computer's own is taken up");
    }

    /// One frame: a 4-byte big-endian length, then that much JSON.
    fn read_frame(stream: &mut UnixStream) -> Option<Value> {
        let mut length = [0; 4];
        stream.read_exact(&mut length).ok()?;
        let mut body = vec![0; usize::try_from(u32::from_be_bytes(length)).ok()?];
        stream.read_exact(&mut body).ok()?;
        serde_json::from_slice(&body).ok()
    }

    fn write_frame(stream: &mut UnixStream, frame: &Value) -> io::Result<()> {
        let body = serde_json::to_vec(frame).map_err(io::Error::other)?;
        let length = u32::try_from(body.len()).map_err(io::Error::other)?;
        stream.write_all(&length.to_be_bytes())?;
        stream.write_all(&body)
    }

    /// Accepts a client on `listener`, welcomes it and answers its Subscribe with no
    /// confirmations waiting. Returns the connected stream, or `None` when a step of
    /// the exchange fails.
    fn serve_subscribe(listener: &UnixListener) -> Option<UnixStream> {
        let (mut stream, _addr) = listener.accept().ok()?;
        read_frame(&mut stream)?;
        let welcome = json!({"outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake"});
        write_frame(&mut stream, &welcome).ok()?;
        let request = read_frame(&mut stream)?;
        let outcome = json!({"ok": {"type": "control", "control": "subscribed", "pending": [], "notifications": []}});
        let response = json!({"frame": "response", "id": request["id"], "outcome": outcome});
        write_frame(&mut stream, &response).ok()?;
        Some(stream)
    }

    #[tokio::test]
    async fn a_subscribe_that_fails_while_the_connection_is_down_is_tried_again() {
        let path = std::env::temp_dir().join(format!(
            "ensemblr-app-control-pump-{}.sock",
            std::process::id()
        ));
        let _stale = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).expect("the test socket can be bound");
        let (commands, daemon_commands) = std_mpsc::channel::<()>();
        let (hung_up, hang_up_seen) = tokio::sync::mpsc::unbounded_channel::<()>();
        let daemon_path = path.clone();
        let daemon = std::thread::spawn(move || {
            // Welcome the client, then hang up for good: no connection,
            // no listener, no socket file.
            let (mut stream, _addr) = listener.accept().expect("the client connects");
            read_frame(&mut stream).expect("the client says hello");
            let welcome =
                json!({"outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake"});
            write_frame(&mut stream, &welcome).expect("the client is welcomed");
            drop(stream);
            drop(listener);
            let _removed = std::fs::remove_file(&daemon_path);
            let _gone = hung_up.send(());
            // Come back at the same path.
            daemon_commands.recv().ok();
            let listener = UnixListener::bind(&daemon_path).expect("the socket can be rebound");
            let _kept = serve_subscribe(&listener).expect("the subscribe is served");
            daemon_commands.recv().ok();
        });

        let run = async {
            let mut hang_up_seen = hang_up_seen;
            let client = Client::connect(&path, "test")
                .await
                .expect("the client connects");
            hang_up_seen.recv().await.expect("the daemon hangs up");
            let (sender, mut events) = tokio::sync::mpsc::unbounded_channel();
            let pump = tokio::spawn(async move { super::pump(&client, &sender).await });
            // Long enough for the first subscribe to fail and sleep.
            tokio::time::sleep(Duration::from_millis(200)).await;
            commands.send(()).expect("the daemon thread listens");
            let notifications = events.recv().await;
            let event = events.recv().await;
            pump.abort();
            (notifications, event, commands)
        };
        let (notifications, event, commands) = tokio::time::timeout(Duration::from_secs(20), run)
            .await
            .expect("the pump subscribes again in time");
        drop(commands);
        daemon.join().expect("the daemon thread ends");
        let _removed = std::fs::remove_file(&path);

        assert_eq!(notifications, Some(ControlEvent::Notifications(Vec::new())));
        assert_eq!(event, Some(ControlEvent::Confirmations(Vec::new())));
    }
}
