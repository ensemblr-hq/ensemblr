//! The app's one connection to the daemon, the summaries it follows, and
//! what the user has selected (phase 7, Builder B).
//!
//! [`AppState::connect`] follows every summary through the client on the
//! I/O runtime, reconnecting as the client does, and applies each change
//! through one entry point, [`AppState::receive`], so views, tests and
//! snapshots see the same thing; [`AppState::offline`] is the same state
//! with no daemon, for snapshots and view tests, which feed it fixtures
//! (Concierge's pattern).
//!
//! Selecting a Workspace keeps its model in a small cache
//! (`model::switch`), so switching back builds nothing, and follows the
//! detail of the one Workspace on screen only (ADR 0108).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

use ensemblr_client::{
    Client, ClientError, Notice, WorkspaceSummary, WorkspacesEvent, connect_or_start,
    daemon_program,
};
use ensemblr_core::paths::Places;
use ensemblr_core::{BoardColumn, ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, AppContext as _, Context, Entity, EventEmitter, Subscription, Task};

use crate::model::board::Direction;
use crate::model::chat::ChatTabs;
use crate::model::cutover::CutoverModel;
use crate::model::daemon_down::{DaemonDown, next_wait};
use crate::model::linear::LinearModel;
use crate::model::sidebar;
use crate::model::switch::Recent;
use crate::model::workspaces::{Changed, Everything, Store};
use crate::model::{Connection, View};
use crate::runtime::Io;
use crate::state::layout::SavedLayout;
use crate::state::workspace::WorkspaceModel;
use crate::strings::{failures, notices};
use tokio::sync::mpsc::UnboundedSender;

/// How the app introduces itself to the daemon.
const CLIENT_NAME: &str = concat!("ensemblr-app ", env!("CARGO_PKG_VERSION"));

/// What a request brings back: the Workspace as it is now, when the
/// answer carries it, and what went differently from what was asked.
type Answer = (Option<WorkspaceSummary>, Vec<Notice>);

/// A Workspace's change as a request's [`Answer`].
fn changed(changed: ensemblr_client::Changed) -> Answer {
    (Some(changed.summary), changed.notices)
}

/// What the pump hands the app.
#[derive(Debug)]
pub(crate) enum Feed {
    /// Connected and subscribed: everything, as it is now.
    Connected {
        /// The client, for requests.
        client: Client,
        /// Every summary.
        everything: Everything,
    },
    /// One change.
    Event(WorkspacesEvent),
    /// Connecting failed, or the subscription ended; why.
    Failed(ClientError),
}

/// What a command asks a view to do that needs the view itself: the
/// views subscribe, as commands' handlers sit on the window's root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Focus the sidebar's filter.
    SearchWorkspaces,
    /// Move the Board's selection.
    Select(Direction),
    /// Move the Board's selected card.
    Move(Direction),
    /// Open the Board's selected card's menu.
    CardMenu,
    /// Unfold a Project in the sidebar: a Workspace arrived in it.
    Reveal(ProjectId),
    /// Draw a card lifted over a column, as a drag would: the snapshots'
    /// way to show one, as no pointer drags there.
    #[cfg(any(test, feature = "ui-snapshots"))]
    ShowDrag {
        /// The card.
        workspace: WorkspaceId,
        /// The column it is over.
        column: BoardColumn,
        /// Where its placeholder goes.
        index: usize,
    },
}

/// The app's state.
#[derive(Default)]
pub(crate) struct AppState {
    pub(super) client: Option<Client>,
    connection: Connection,
    /// Why the daemon can't be reached, while it can't.
    down: DaemonDown,
    /// The last lines of the daemon's log, while `down` points at it.
    down_log: Vec<String>,
    store: Store,
    view: View,
    /// The view Settings or the wizard covers, which leaving them shows
    /// again (phase 15).
    under: View,
    pub(super) selected: Option<WorkspaceId>,
    /// The Board's keyboard selection: on the Board, what commands act on.
    cursor: Option<WorkspaceId>,
    /// What the last change did, for the views that splice their rows.
    changed: Option<Changed>,
    pub(super) io: Option<Io>,
    places: Option<Places>,
    pump: Option<Task<()>>,
    recent: Recent,
    pub(super) models: BTreeMap<WorkspaceId, Entity<WorkspaceModel>>,
    /// Redraws the shell when the selected Workspace's detail changes.
    selected_model: Option<Subscription>,
    /// Every Workspace's chat tabs and drafts (phase 8).
    chat: ChatTabs,
    /// The dock of the Workspace on screen (phase 9, `app/dock.rs`).
    dock: Option<crate::model::dock::DockFacts>,
    /// The sync overview (phase 16, `model::sync`), which C's feed keeps.
    sync: crate::model::sync::SyncModel,
    /// Linear's accounts, rows and detail (phase 14).
    pub(super) linear: LinearModel,
    /// What the Secrets of each Workspace's last launch went wrong with,
    /// shown in that Workspace until the Integrations change.
    pub(super) secrets_notices: BTreeMap<WorkspaceId, String>,
    /// The Integrations feed, once connected.
    pub(super) integrations_pump: Option<Task<()>>,
    /// The Backlog's Tracker issues (phase 14, `state::trackers`).
    pub(crate) trackers: crate::state::trackers::Trackers,
    /// The one-time Release cutover review (phase 17).
    pub(super) cutover: CutoverModel,
    /// The Projects a new Workspace is being made in, each until its
    /// request is answered and [`create::CREATE_SPACING`] has passed: a double
    /// click on `+` makes one Workspace.
    creating: BTreeSet<ProjectId>,
    /// The Project History shows the archive of, from its header's menu;
    /// `None` for every Project's.
    history_project: Option<ProjectId>,
}

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppState")
            .field("connection", &self.connection)
            .field("view", &self.view)
            .field("selected", &self.selected)
            .field("revision", &self.store.revision())
            .finish_non_exhaustive()
    }
}

impl EventEmitter<Ask> for AppState {}

impl AppState {
    /// Connects to the daemon at `places`, starting it if no socket
    /// answers, and follows every summary.
    pub(crate) fn connect(io: &Io, places: Places, cx: &mut Context<'_, Self>) -> Self {
        let mut state = Self {
            io: Some(io.clone()),
            places: Some(places),
            ..Self::default()
        };
        state.follow(cx);
        state
    }

    /// The state with no daemon: connecting, nothing known.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn offline() -> Self {
        Self::default()
    }

    /// The state with `workspace` selected, for fixtures, which have no
    /// GPUI context to select it with.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn selecting(mut self, workspace: WorkspaceId) -> Self {
        self.selected = Some(workspace);
        self.cursor = Some(workspace);
        self
    }

    /// The client, once connected.
    pub(crate) const fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    /// Where the connection stands.
    pub(crate) const fn connection(&self) -> Connection {
        self.connection
    }

    /// Why the daemon can't be reached, while it can't.
    pub(crate) const fn daemon_down(&self) -> &DaemonDown {
        &self.down
    }

    /// The last lines of the daemon's log, when the no-daemon screen
    /// points at one.
    pub(crate) fn daemon_log_tail(&self) -> &[String] {
        &self.down_log
    }

    /// The log's last lines, for deterministic scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_daemon_log_tail(&mut self, lines: Vec<String>) {
        self.down_log = lines;
    }

    /// Every summary.
    pub(crate) const fn store(&self) -> &Store {
        &self.store
    }

    /// The sync overview (phase 16).
    pub(crate) const fn sync(&self) -> &crate::model::sync::SyncModel {
        &self.sync
    }

    /// The sync overview, for C's feed to change.
    pub(crate) const fn sync_mut(&mut self) -> &mut crate::model::sync::SyncModel {
        &mut self.sync
    }

    /// What the centre shows.
    pub(crate) const fn view(&self) -> View {
        self.view
    }

    /// The selected Workspace.
    pub(crate) const fn selected(&self) -> Option<WorkspaceId> {
        self.selected
    }

    /// The Board's keyboard selection.
    pub(crate) const fn cursor(&self) -> Option<WorkspaceId> {
        self.cursor
    }

    /// What the last change did.
    pub(crate) const fn last_change(&self) -> Option<Changed> {
        self.changed
    }

    /// The Workspace commands act on: the Board's selection on the Board,
    /// the selected one elsewhere; only a live one.
    pub(crate) fn target(&self) -> Option<WorkspaceId> {
        let target = match self.view {
            View::Board => self.cursor,
            View::Workspace | View::History => self.selected,
            // Nothing under Settings or the wizard is acted on.
            View::Linear | View::Cutover | View::Settings(_) | View::Onboarding => None,
        };
        target.filter(|id| self.store.live().any(|workspace| workspace.id == *id))
    }

    /// A cached Workspace's model: Copy Path reads its folder (phase 15).
    pub(crate) fn model(&self, workspace: WorkspaceId) -> Option<&Entity<WorkspaceModel>> {
        self.models.get(&workspace)
    }

    /// Selects `workspace` and shows it: its summary at once, its detail
    /// once its subscription answers (phase 7 §2.7).
    pub(crate) fn select(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let previous = self.selected.replace(workspace);
        if let Some(previous) = previous.filter(|previous| *previous != workspace) {
            self.close(previous, cx);
        }
        self.view = View::Workspace;
        self.under = View::Workspace;
        self.cursor = Some(workspace);
        if let Some(evicted) = self.recent.touch(workspace) {
            self.models.remove(&evicted);
        }
        self.models
            .entry(workspace)
            .or_insert_with(|| cx.new(|_| WorkspaceModel::new(workspace)));
        let model = self.models.get(&workspace).cloned();
        self.selected_model = model.map(|model| {
            cx.observe(&model, move |app, _, cx| {
                if app.selected == Some(workspace) {
                    cx.notify();
                }
            })
        });
        self.open(workspace, cx);
        cx.notify();
    }

    /// Moves the Board's selection to `workspace`.
    pub(crate) fn set_cursor(
        &mut self,
        workspace: Option<WorkspaceId>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.cursor != workspace {
            self.cursor = workspace;
            cx.notify();
        }
    }

    /// Follows `workspace`'s detail, when connected.
    fn open(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io), Some(model)) =
            (&self.client, &self.io, self.models.get(&workspace))
        else {
            return;
        };
        let (client, io) = (client.clone(), io.clone());
        model.update(cx, |model, cx| model.open(client, &io, cx));
    }

    /// Stops following `workspace`'s detail; its model keeps the last one.
    fn close(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        if let Some(model) = self.models.get(&workspace) {
            model.update(cx, WorkspaceModel::close);
        }
    }

    /// Starts following the daemon, or starts over: right away, rather
    /// than at the next retry.
    pub(crate) fn retry(&mut self, cx: &mut Context<'_, Self>) {
        if self.io.is_none() {
            return;
        }
        self.connection = Connection::Connecting;
        cx.notify();
        self.follow(cx);
    }

    /// Runs the pump that follows every summary, in place of one already
    /// running: dropping its task drops the channel, and the pump stops.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(io), Some(places)) = (&self.io, &self.places) else {
            return;
        };
        let places = places.clone();
        let mut feed = io.forward(move |sender| follow_summaries(sender, places));
        self.pump = Some(cx.spawn(async move |this, cx| {
            while let Some(feed) = feed.recv().await {
                if this.update(cx, |app, cx| app.receive(feed, cx)).is_err() {
                    return;
                }
            }
        }));
    }

    /// Applies one feed: the one entry point every change goes through.
    pub(crate) fn receive(&mut self, feed: Feed, cx: &mut Context<'_, Self>) {
        let connected = matches!(&feed, Feed::Connected { .. });
        let before = self.selected;
        let arrival = self.arrival(&feed);
        let changed = self.fold(feed);
        // Archived while shown: stop following the detail it no longer has.
        if let Some(left) = before.filter(|_| self.selected.is_none()) {
            self.close(left, cx);
        }
        if connected {
            self.follow_integrations(cx);
        }
        if let Some(selected) = self.selected
            && self.connection == Connection::Ready
        {
            // A new client after a failure: the detail follows it too.
            self.open_if_shown(selected, cx);
        }
        if changed != Changed::Nothing || self.changed.is_none() {
            self.changed = Some(changed);
        }
        if let Some(arrival) = arrival {
            self.arrived(arrival, cx);
        }
        crate::state::trackers::follow(self, cx);
        cx.notify();
    }

    /// The feed folded in, without a GPUI context: fixtures use it.
    pub(crate) fn fold(&mut self, feed: Feed) -> Changed {
        let changed = match feed {
            Feed::Connected { client, everything } => {
                self.client = Some(client);
                self.connection = Connection::Ready;
                self.store.reset(everything)
            }
            Feed::Event(event) => {
                match &event {
                    WorkspacesEvent::Disconnected => self.connection = Connection::Connecting,
                    WorkspacesEvent::Resubscribed { .. } => self.connection = Connection::Ready,
                    _ => {}
                }
                self.store.apply(event)
            }
            Feed::Failed(error) => {
                self.down = DaemonDown::of(&error);
                // A few KB, read once per failed start, which backs off
                // to one every 30 s.
                self.down_log = self
                    .down
                    .log()
                    .map(crate::model::daemon_down::log_tail)
                    .unwrap_or_default();
                self.connection = if matches!(error, ClientError::Incompatible { .. }) {
                    Connection::Incompatible
                } else {
                    Connection::Unreachable
                };
                Changed::Nothing
            }
        };
        self.forget_the_gone();
        // A draft tab's Session may land here before its answer does.
        self.chat.adopt(&self.store);
        changed
    }

    /// Follows `workspace`'s detail again if it is on screen and its
    /// follow ended with the old client.
    fn open_if_shown(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let following = self
            .models
            .get(&workspace)
            .is_some_and(|model| model.read(cx).is_following());
        if self.view == View::Workspace && !following {
            self.open(workspace, cx);
        }
    }

    /// Drops the selection, the Board's and the cache of Workspaces that
    /// are no longer there; an archived one leaves the selection too.
    fn forget_the_gone(&mut self) {
        let store = &self.store;
        let gone = |id: &WorkspaceId| store.workspace(*id).is_none();
        let live = |id: &WorkspaceId| store.live().any(|workspace| workspace.id == *id);
        if self.selected.as_ref().is_some_and(|id| !live(id)) {
            self.selected = None;
            self.selected_model = None;
        }
        if self.cursor.as_ref().is_some_and(gone) {
            self.cursor = None;
        }
        let dropped: Vec<WorkspaceId> = self.models.keys().copied().filter(|id| gone(id)).collect();
        for id in dropped {
            self.models.remove(&id);
            self.recent.forget(id);
        }
    }

    /// Selects the next or previous Workspace in the sidebar's order.
    pub(crate) fn step(&mut self, layout: &SavedLayout, forward: bool, cx: &mut Context<'_, Self>) {
        let order = sidebar::order(&self.store, layout);
        if let Some(next) = sidebar::step(&order, self.selected, forward) {
            self.select(next, cx);
        }
    }

    /// Selects the first Workspace that waits for the user, in the
    /// sidebar's order.
    pub(crate) fn jump_to_needs_you(&mut self, layout: &SavedLayout, cx: &mut Context<'_, Self>) {
        let waiting: Vec<WorkspaceId> = self.store.needing_you().map(|w| w.id).collect();
        let first = sidebar::order(&self.store, layout)
            .into_iter()
            .find(|id| waiting.contains(id));
        if let Some(first) = first {
            self.select(first, cx);
        }
    }

    /// The Project a new Workspace goes in: the selected Workspace's, else
    /// the first.
    pub(crate) fn project_for_new(&self, layout: &SavedLayout) -> Option<ProjectId> {
        self.target()
            .or(self.selected)
            .and_then(|id| self.store.workspace(id))
            .map(|workspace| workspace.project)
            .or_else(|| sidebar::projects(&self.store, layout).first().copied())
    }

    /// Runs `work` on the client on the I/O runtime; its summary, when it
    /// has one, goes into the store at once, and its notices or a refusal
    /// are said in `window`. Nothing runs while disconnected.
    fn request<F>(
        &self,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        if self.client.is_none() || self.io.is_none() {
            return Task::ready(false);
        }
        let answer = self.answer(work, window, cx);
        cx.spawn(async move |_, cx| match answer.await {
            Ok(_) => true,
            Err(error) => {
                if let Some(window) = window {
                    cx.update(|cx| refused(window, &error, cx));
                }
                false
            }
        })
    }

    /// [`Self::request`] without the refusal's toast: the Workspace the
    /// answer changed, or why the daemon refused, for a view that says it
    /// in place. Notices are still said in `window`.
    fn answer<F>(
        &self,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Option<WorkspaceId>, ClientError>>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (&self.client, &self.io) else {
            return Task::ready(Err(ClientError::Disconnected));
        };
        let running = io.run(work(client.clone()));
        cx.spawn(async move |this, cx| {
            let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
            match outcome {
                Ok((summary, notices)) => {
                    let id = summary.as_ref().map(|summary| summary.id);
                    let _gone = this.update(cx, |app, cx| {
                        if let Some(summary) = summary {
                            app.changed =
                                Some(app.store.apply(WorkspacesEvent::WorkspaceChanged(summary)));
                            cx.notify();
                        }
                        if let Some(window) = window {
                            told(window, &notices, cx);
                        }
                    });
                    Ok(id)
                }
                Err(error) => {
                    tracing::warn!(%error, "the daemon refused");
                    Err(error)
                }
            }
        })
    }

    /// Moves `workspace` to `column`, before `before` there or last.
    pub(crate) fn set_column(
        &self,
        workspace: WorkspaceId,
        column: BoardColumn,
        before: Option<WorkspaceId>,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .set_column(workspace, column, before)
                    .await
                    .map(changed)
            },
            window,
            cx,
        )
    }

    /// Pins or unpins `workspace`.
    pub(crate) fn set_pinned(
        &self,
        workspace: WorkspaceId,
        pinned: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move { client.set_pinned(workspace, pinned).await.map(changed) },
            window,
            cx,
        )
    }

    /// Renames `workspace` as the user does: its branch follows when the
    /// Workspace cut it (ADR 0043 §6).
    pub(crate) fn rename(
        &self,
        workspace: WorkspaceId,
        name: String,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .rename_workspace(workspace, Some(name), None)
                    .await
                    .map(changed)
            },
            window,
            cx,
        )
    }

    /// Archives `workspace`: keeps its work, removes its worktree.
    pub(crate) fn archive(
        &self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .archive_workspace(workspace)
                    .await
                    .map(|archived| (Some(archived.summary), archived.notices))
            },
            window,
            cx,
        )
    }

    /// Puts archived `workspace`'s worktree back.
    pub(crate) fn restore(
        &self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move { client.restore_workspace(workspace).await.map(changed) },
            window,
            cx,
        )
    }

    /// Deletes `workspace` for good; the summaries say it's gone.
    pub(crate) fn delete(
        &self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .delete_workspace(workspace)
                    .await
                    .map(|()| (None, Vec::new()))
            },
            window,
            cx,
        )
    }

    /// Opens the checkout at `path` as a Project.
    pub(crate) fn add_project(
        &self,
        path: PathBuf,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move { client.add_project(path).await.map(|_| (None, Vec::new())) },
            window,
            cx,
        )
    }
}

/// Says in `window`, in a toast, why the daemon refused or couldn't be
/// reached. A closed window hears nothing.
fn refused(window: AnyWindowHandle, error: &ClientError, cx: &mut gpui::App) {
    crate::state::toast::error(window, failures::of(error), cx);
}

/// Says in `window`, a toast each, what went differently from what was
/// asked.
fn told(window: AnyWindowHandle, said: &[Notice], cx: &mut gpui::App) {
    if said.is_empty() {
        return;
    }
    for notice in said {
        crate::state::toast::info(window, notices::of(notice), cx);
    }
}

/// Connects, then follows every summary until nobody listens. While the
/// daemon can't be reached it tries again, waiting longer each time the
/// same reason stands ([`next_wait`]).
async fn follow_summaries(sender: UnboundedSender<Feed>, places: Places) {
    // Waiting on the daemon is cancel safe, so stop the moment nobody
    // listens rather than at the next thing to send.
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&sender, &places) => {}
    }
}

async fn pump(sender: &UnboundedSender<Feed>, places: &Places) {
    let mut wait = None;
    let mut reason = String::new();
    let (client, mut subscription) = loop {
        match subscribe(places).await {
            Ok(connected) => break connected,
            Err(error) => {
                let retry = !matches!(error, ClientError::Incompatible { .. });
                let said = error.to_string();
                let next = next_wait(wait, said == reason);
                (wait, reason) = (Some(next), said);
                if sender.send(Feed::Failed(error)).is_err() || !retry {
                    return;
                }
                tokio::time::sleep(next).await;
            }
        }
    };
    let connected = Feed::Connected {
        client,
        everything: Everything {
            projects: subscription.projects().to_vec(),
            workspaces: subscription.workspaces().to_vec(),
            sessions: subscription.sessions().to_vec(),
            harnesses: subscription.harnesses().to_vec(),
        },
    };
    if sender.send(connected).is_err() {
        return;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(event) => Feed::Event(event),
            Err(error) => {
                let _gone = sender.send(Feed::Failed(error));
                return;
            }
        };
        if sender.send(feed).is_err() {
            return;
        }
    }
}

async fn subscribe(
    places: &Places,
) -> Result<(Client, ensemblr_client::WorkspacesSubscription), ClientError> {
    let client = connect_or_start(places, CLIENT_NAME, &daemon_program()).await?;
    let subscription = client.subscribe_workspaces().await?;
    Ok((client, subscription))
}

mod arrival;
mod chat;
mod create;
mod dock;
#[cfg(test)]
mod tests;
mod views;
