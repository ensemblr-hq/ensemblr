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

use std::sync::Arc;

use ensemblr_client::{
    Client, ClientError, DaemonStatus, Dial, Notice, WorkspaceSummary, WorkspacesEvent,
    connect_or_start, daemon_program,
};
use ensemblr_core::paths::Places;
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, AppContext as _, Context, Entity, EventEmitter, Subscription, Task};

use crate::model::board::Direction;
use crate::model::chat::ChatTabs;
use crate::model::cutover::CutoverModel;
use crate::model::daemon_down::{DaemonDown, next_wait};
use crate::model::environment::{At, ProjectAt, SavedEnvironment, WsKey};
use crate::model::linear::LinearModel;
use crate::model::project::{self, AppProject};
use crate::model::sidebar;
use crate::model::switch::Recent;
use crate::model::work_state::{Busy, Pending, Standing, standing};
use crate::model::workspaces::{Changed, Everything, Store};
use crate::model::{Connection, View};
use crate::runtime::Io;
use crate::state::environments::add::Failure;
use crate::state::environments::{EnvironmentConn, Environments, Slot};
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
    /// What the daemon said about itself, once, before it is connected.
    Status(DaemonStatus),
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
    /// A Workspace of this Project was made on this Environment: `+` makes
    /// the next one there (the layout keeps it).
    LastEnvironment(ProjectAt),
    /// Open the Environment picker of the selected Workspace's draft.
    OpenEnvironmentPicker,
    /// Draw a card lifted over a column, as a drag would: the snapshots'
    /// way to show one, as no pointer drags there.
    #[cfg(any(test, feature = "ui-snapshots"))]
    ShowDrag {
        /// The card.
        workspace: WorkspaceId,
        /// The column it is over.
        column: ensemblr_core::BoardColumn,
        /// Where its placeholder goes.
        index: usize,
    },
}

/// The app's state.
#[derive(Default)]
pub(crate) struct AppState {
    /// One connection per Environment: the own one, and each saved one
    /// (phase 19). The window-wide reads (`client`, `connection`, `store`)
    /// are the own Environment's.
    pub(super) environments: Environments,
    /// Every Ready Environment's summaries in one [`Store`], while more than
    /// one is Ready: what the sidebar, the Board and everything that looks a
    /// Workspace up read (phase 19). Ids are UUID v7, so nothing clashes.
    /// `None` with one, when the own Environment's Store is the whole.
    merged: Option<Store>,
    /// The Environments `merged` holds, in order.
    merged_from: Vec<ensemblr_core::EnvironmentId>,
    view: View,
    /// The view Settings or the wizard covers, which leaving them shows
    /// again (phase 15).
    under: View,
    pub(super) selected: Option<WsKey>,
    /// The Board's keyboard selection: on the Board, what commands act on.
    cursor: Option<WsKey>,
    /// What the last change did, for the views that splice their rows.
    changed: Option<Changed>,
    pub(super) io: Option<Io>,
    pub(super) places: Option<Places>,
    recent: Recent,
    pub(super) models: BTreeMap<WsKey, Entity<WorkspaceModel>>,
    /// Redraws the shell when the selected Workspace's detail changes.
    selected_model: Option<Subscription>,
    /// Every Workspace's chat tabs and drafts (phase 8).
    chat: ChatTabs,
    /// The dock of the Workspace on screen (phase 9, `app/dock.rs`).
    dock: Option<crate::model::dock::DockFacts>,
    /// Linear's accounts, rows and detail (phase 14).
    pub(super) linear: LinearModel,
    /// What the Secrets of each Workspace's last launch went wrong with,
    /// shown in that Workspace until the Integrations change.
    pub(super) secrets_notices: BTreeMap<WsKey, String>,
    /// The Workspaces whose Secrets notice the user dismissed: none shows
    /// there again until the app starts again.
    pub(super) secrets_dismissed: BTreeSet<WsKey>,
    /// The Integrations feed, once connected.
    pub(super) integrations_pump: Option<Task<()>>,
    /// The Backlog's Tracker issues (phase 14, `state::trackers`).
    pub(crate) trackers: crate::state::trackers::Trackers,
    /// The one-time Release cutover review (phase 17).
    pub(super) cutover: CutoverModel,
    /// The Projects a new Workspace is being made in, each until its
    /// request is answered and [`create::CREATE_SPACING`] has passed: a double
    /// click on `+` makes one Workspace.
    creating: BTreeSet<ProjectAt>,
    /// The Environment switches under way or just failed, by Workspace
    /// (`app/switching`).
    switching: BTreeMap<WorkspaceId, crate::model::environment_picker::Switching>,
    /// What the Workspaces made here were made from, for a switch to ask
    /// the other Environment for the same.
    sources: BTreeMap<WorkspaceId, ensemblr_client::NewWorkspace>,
    /// The work of each switch.
    switch_tasks: BTreeMap<WorkspaceId, Task<()>>,
    /// The Project History shows the archive of, from its header's menu;
    /// `None` for every Project's.
    history_project: Option<ProjectAt>,
    /// The Workspaces the user confirmed an archive, a restore or a delete
    /// of, until the daemon answers (`model::work_state`).
    pending: Pending,
}

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppState")
            .field("connection", &self.environments.own.connection)
            .field("view", &self.view)
            .field("selected", &self.selected)
            .field("revision", &self.environments.own.store.revision())
            .finish_non_exhaustive()
    }
}

impl EventEmitter<Ask> for AppState {}

impl AppState {
    /// Connects to the daemon at `places`, starting it if no socket
    /// answers, and follows every summary.
    pub(crate) fn connect(io: &Io, places: Places, cx: &mut Context<'_, Self>) -> Self {
        let saved = super::environments::saved::load(&super::environments::saved::file(&places));
        Self::connect_with(io, places, &saved, cx)
    }

    /// [`Self::connect`], and to each of `saved`'s Environments too, over
    /// SSH: the app's own list (ADR 0190).
    pub(crate) fn connect_with(
        io: &Io,
        places: Places,
        saved: &[SavedEnvironment],
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut state = Self {
            io: Some(io.clone()),
            places: Some(places),
            environments: Environments {
                own: EnvironmentConn::default(),
                others: Vec::new(),
            },
            ..Self::default()
        };
        // Each saved Environment asks for its passwords through the app's
        // askpass, which needs the places the state now holds.
        state.environments.others = saved
            .iter()
            .map(|saved| state.connection_of(saved))
            .collect();
        state.follow(cx);
        state
    }

    /// Adds an Environment reached through `dial`, and follows it: the
    /// tests' way to have a second one without an `ssh`.
    #[cfg(test)]
    pub(crate) fn add_dialed(
        &mut self,
        id: ensemblr_core::EnvironmentId,
        name: &str,
        dial: Arc<dyn Dial>,
        cx: &mut Context<'_, Self>,
    ) {
        let mut conn = EnvironmentConn::saved(
            id,
            name.to_owned(),
            crate::model::environment::Reach::default(),
        );
        conn.dial = Some(dial);
        self.environments.others.push(conn);
        let slot = Slot::Other(self.environments.others.len() - 1);
        self.follow_slot(slot, cx);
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
        let key = self.key(workspace);
        self.selected = Some(key);
        self.cursor = Some(key);
        self
    }

    /// The client, once connected.
    pub(crate) const fn client(&self) -> Option<&Client> {
        self.environments.own.client.as_ref()
    }

    /// Where the connection stands.
    pub(crate) const fn connection(&self) -> Connection {
        self.environments.own.connection
    }

    /// Why the daemon can't be reached, while it can't.
    pub(crate) const fn daemon_down(&self) -> &DaemonDown {
        &self.environments.own.down
    }

    /// The last lines of the daemon's log, when the no-daemon screen
    /// points at one.
    pub(crate) fn daemon_log_tail(&self) -> &[String] {
        &self.environments.own.down_log
    }

    /// The log's last lines, for deterministic scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_daemon_log_tail(&mut self, lines: Vec<String>) {
        self.environments.own.down_log = lines;
    }

    /// Every summary of every Ready Environment.
    pub(crate) fn store(&self) -> &Store {
        self.merged.as_ref().unwrap_or(&self.environments.own.store)
    }

    /// The Stores the Projects are merged from, each with its Environment:
    /// the Ready ones when several are, else the own.
    pub(crate) fn project_stores(&self) -> Vec<(ensemblr_core::EnvironmentId, &Store)> {
        if self.merged.is_some() {
            self.environments.stores().collect()
        } else {
            vec![(self.environments.own_key(), &self.environments.own.store)]
        }
    }

    /// The Projects, one for every origin, in the user's order.
    pub(crate) fn projects(&self, layout: &SavedLayout) -> Vec<AppProject> {
        project::projects(self.project_stores(), layout)
    }

    /// Whether the app has more than one Environment in its list: what makes
    /// rows and cards say which one they are on.
    pub(crate) fn has_several_environments(&self) -> bool {
        !self.environments.others.is_empty()
    }

    /// What the centre shows.
    pub(crate) const fn view(&self) -> View {
        self.view
    }

    /// The Environment that holds `workspace`: the one whose Store lists
    /// it, else the own.
    pub(crate) fn key(&self, workspace: WorkspaceId) -> WsKey {
        let env = self
            .environments
            .holding(workspace)
            .unwrap_or_else(|| self.environments.own_key());
        At::new(env, workspace)
    }

    /// The Environment that holds `project`: the one whose Store lists it,
    /// else the own.
    pub(crate) fn project_key(&self, project: ProjectId) -> ProjectAt {
        let env = self
            .environments
            .all()
            .find(|(_, conn)| conn.duplicate_of.is_none() && conn.store.project(project).is_some())
            .and_then(|(_, conn)| conn.id)
            .unwrap_or_else(|| self.environments.own_key());
        At::new(env, project)
    }

    /// The client of the Environment `env`, while it is connected.
    pub(crate) fn client_for(&self, env: ensemblr_core::EnvironmentId) -> Option<&Client> {
        self.environments.client(env)
    }

    /// The client of the Environment that holds `key`.
    pub(crate) fn client_of(&self, key: WsKey) -> Option<&Client> {
        self.client_for(key.env)
    }

    /// The selected Workspace.
    pub(crate) fn selected(&self) -> Option<WorkspaceId> {
        self.selected.map(|key| key.id)
    }

    /// The Board's keyboard selection.
    pub(crate) fn cursor(&self) -> Option<WorkspaceId> {
        self.cursor.map(|key| key.id)
    }

    /// What the last change did.
    pub(crate) const fn last_change(&self) -> Option<Changed> {
        self.changed
    }

    /// The Workspace commands act on: the Board's selection on the Board,
    /// the selected one elsewhere; only a live one.
    pub(crate) fn target(&self) -> Option<WorkspaceId> {
        let target = match self.view {
            View::Board => self.cursor(),
            View::Workspace | View::History => self.selected(),
            // Nothing under Settings or the wizard is acted on.
            View::Linear | View::Cutover | View::Settings(_) | View::Onboarding => None,
        };
        target.filter(|id| self.store().live().any(|workspace| workspace.id == *id))
    }

    /// Where `workspace` stands: busy while the daemon works on it or the
    /// user's request is on its way, missing without its worktree.
    pub(crate) fn standing(&self, workspace: WorkspaceId) -> Standing {
        self.store()
            .workspace(workspace)
            .map_or(Standing::Ready, |summary| {
                standing(summary.state, self.pending.get(self.key(workspace)))
            })
    }

    /// Every busy Workspace, live or archived, and what it waits for.
    pub(crate) fn busy_workspaces(&self) -> BTreeMap<WorkspaceId, Busy> {
        self.store()
            .workspaces()
            .filter_map(|summary| {
                let busy =
                    standing(summary.state, self.pending.get(self.key(summary.id))).busy()?;
                Some((summary.id, busy))
            })
            .collect()
    }

    /// Holds `workspace` busy with `busy` until `request` is answered.
    fn held(
        &mut self,
        workspace: WorkspaceId,
        busy: Busy,
        request: impl FnOnce(&Self, &mut Context<'_, Self>) -> Task<bool>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let key = self.key(workspace);
        self.pending.hold(key, busy);
        cx.notify();
        let answer = request(self, cx);
        cx.spawn(async move |this, cx| {
            let done = answer.await;
            let _gone = this.update(cx, |app, cx| {
                if app.pending.settle(key) {
                    cx.notify();
                }
            });
            done
        })
    }

    /// A cached Workspace's model: Copy Path reads its folder (phase 15).
    pub(crate) fn model(&self, workspace: WorkspaceId) -> Option<&Entity<WorkspaceModel>> {
        self.models.get(&self.key(workspace))
    }

    /// Selects `workspace` and shows it: its summary at once, its detail
    /// once its subscription answers (phase 7 §2.7).
    pub(crate) fn select(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let key = self.key(workspace);
        let previous = self.selected.replace(key);
        if let Some(previous) = previous.filter(|previous| *previous != key) {
            self.close(previous.id, cx);
        }
        self.view = View::Workspace;
        self.under = View::Workspace;
        self.cursor = Some(key);
        if let Some(evicted) = self.recent.touch(key) {
            self.models.remove(&evicted);
        }
        self.models
            .entry(key)
            .or_insert_with(|| cx.new(|_| WorkspaceModel::new(workspace)));
        let model = self.models.get(&key).cloned();
        self.selected_model = model.map(|model| {
            cx.observe(&model, move |app, _, cx| {
                if app.selected == Some(key) {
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
        let workspace = workspace.map(|id| self.key(id));
        if self.cursor != workspace {
            self.cursor = workspace;
            cx.notify();
        }
    }

    /// Follows `workspace`'s detail, when connected.
    fn open(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let key = self.key(workspace);
        let (Some(client), Some(io), Some(model)) =
            (self.client_of(key), &self.io, self.models.get(&key))
        else {
            return;
        };
        let (client, io) = (client.clone(), io.clone());
        model.update(cx, |model, cx| model.open(client, &io, cx));
    }

    /// Stops following `workspace`'s detail; its model keeps the last one.
    fn close(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        if let Some(model) = self.models.get(&self.key(workspace)) {
            model.update(cx, WorkspaceModel::close);
        }
    }

    /// Starts following every daemon, or starts over: right away, rather
    /// than at the next retry.
    pub(crate) fn retry(&mut self, cx: &mut Context<'_, Self>) {
        if self.io.is_none() {
            return;
        }
        self.environments.own.connection = Connection::Connecting;
        cx.notify();
        self.follow(cx);
    }

    /// Runs the pump of each Environment.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let slots: Vec<Slot> = self.environments.all().map(|(slot, _)| slot).collect();
        for slot in slots {
            self.follow_slot(slot, cx);
        }
    }

    /// Runs the pump that follows every summary of `slot`'s Environment, in
    /// place of one already running: dropping its task drops the channel,
    /// and the pump stops.
    pub(in crate::state) fn follow_slot(&mut self, slot: Slot, cx: &mut Context<'_, Self>) {
        let (Some(io), Some(places)) = (&self.io, &self.places) else {
            return;
        };
        let route = match slot {
            Slot::Own => Route::Own(places.clone()),
            Slot::Other(_) => match self
                .environments
                .slot(slot)
                .and_then(|conn| conn.dial.clone())
            {
                Some(dial) => Route::Dialed(dial),
                None => return,
            },
        };
        let mut feed = io.forward(move |sender| follow_summaries(sender, route));
        let task = cx.spawn(async move |this, cx| {
            while let Some(feed) = feed.recv().await {
                if this
                    .update(cx, |app, cx| app.receive_from(slot, feed, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        if let Some(conn) = self.environments.slot_mut(slot) {
            conn.pump = Some(task);
        }
    }

    /// Applies one feed of another Environment: its Store is kept current
    /// and merged into the one the views read.
    fn receive_from(&mut self, slot: Slot, feed: Feed, cx: &mut Context<'_, Self>) {
        if slot == Slot::Own {
            self.receive(feed, cx);
            return;
        }
        let changed = self.fold_slot(slot, feed);
        if changed != Changed::Nothing || self.changed.is_none() {
            self.changed = Some(changed);
        }
        cx.notify();
    }

    /// Applies one feed: the one entry point every change goes through.
    pub(crate) fn receive(&mut self, feed: Feed, cx: &mut Context<'_, Self>) {
        let connected = matches!(&feed, Feed::Connected { .. });
        let before = self.selected();
        let arrival = self.arrival(&feed);
        let changed = self.fold(feed);
        if let Some(status) = &self.environments.own.status {
            crate::state::blobs::Blobs::place(cx, &status.places);
        }
        // Archived while shown: stop following the detail it no longer has.
        if let Some(left) = before.filter(|_| self.selected.is_none()) {
            self.close(left, cx);
        }
        if connected {
            self.follow_integrations(cx);
        }
        if let Some(selected) = self.selected()
            && self.environments.own.connection == Connection::Ready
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
        self.fold_slot(Slot::Own, feed)
    }

    /// `feed` folded into `slot`'s connection.
    fn fold_slot(&mut self, slot: Slot, feed: Feed) -> Changed {
        if let Feed::Status(status) = feed {
            self.environments.identify(slot, status);
            return Changed::Nothing;
        }
        let Some(conn) = self.environments.slot_mut(slot) else {
            return Changed::Nothing;
        };
        // An Environment that is another's folds nothing.
        let duplicate = conn.duplicate_of.is_some();
        let mut incremental = None;
        let changed = match feed {
            Feed::Status(_) => Changed::Nothing,
            Feed::Connected { .. } | Feed::Event(_) if duplicate => Changed::Nothing,
            Feed::Connected { client, everything } => {
                conn.client = Some(client);
                conn.connection = Connection::Ready;
                conn.older = None;
                conn.failure = None;
                conn.store.reset(everything)
            }
            Feed::Event(event) => {
                match &event {
                    WorkspacesEvent::Disconnected => conn.connection = Connection::Connecting,
                    WorkspacesEvent::Resubscribed { .. } => conn.connection = Connection::Ready,
                    // These fold in place, so the merged Store can too.
                    _ => incremental = Some(event.clone()),
                }
                conn.store.apply(event)
            }
            Feed::Failed(error) => {
                conn.down = DaemonDown::of(&error);
                // A few KB, read once per failed start, which backs off
                // to one every 30 s.
                conn.down_log = conn.down.log().map_or_else(
                    || crate::model::environment_picker::dial_details(&error),
                    crate::model::daemon_down::log_tail,
                );
                conn.older = error.older();
                conn.failure = Some(Failure::of(
                    conn.name
                        .as_deref()
                        .unwrap_or(crate::strings::environments::THIS_MACHINE),
                    &error,
                ));
                conn.connection = if matches!(error, ClientError::Incompatible { .. }) {
                    Connection::Incompatible
                } else {
                    Connection::Unreachable
                };
                Changed::Nothing
            }
        };
        self.sync_merged(incremental);
        self.forget_the_gone();
        // A draft tab's Session may land here before its answer does.
        self.chat
            .adopt(self.merged.as_ref().unwrap_or(&self.environments.own.store));
        changed
    }

    /// Keeps `merged` equal to the Ready Environments' Stores together:
    /// `event`, when it folded in place, goes in as it is; anything else
    /// (an Environment arriving, leaving, or starting over) rebuilds it.
    fn sync_merged(&mut self, event: Option<WorkspacesEvent>) {
        let ready: Vec<ensemblr_core::EnvironmentId> =
            self.environments.stores().map(|(env, _)| env).collect();
        if ready.len() < 2 {
            self.merged = None;
            self.merged_from.clear();
            return;
        }
        if let (Some(merged), Some(event), true) =
            (self.merged.as_mut(), event, ready == self.merged_from)
        {
            merged.apply(event);
            return;
        }
        let revision = self
            .merged
            .as_ref()
            .map_or(0, Store::revision)
            .max(self.environments.own.store.revision());
        self.merged = Some(Store::merged(
            self.environments.stores().map(|(_, store)| store),
            revision + 1,
        ));
        self.merged_from = ready;
    }

    /// Follows `workspace`'s detail again if it is on screen and its
    /// follow ended with the old client.
    fn open_if_shown(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let following = self
            .models
            .get(&self.key(workspace))
            .is_some_and(|model| model.read(cx).is_following());
        if self.view == View::Workspace && !following {
            self.open(workspace, cx);
        }
    }

    /// Drops the selection, the Board's and the cache of Workspaces that
    /// are no longer there; an archived one leaves the selection too.
    fn forget_the_gone(&mut self) {
        let environments = &self.environments;
        let gone = |key: &WsKey| {
            environments
                .get(key.env)
                .is_none_or(|conn| conn.store.workspace(key.id).is_none())
        };
        let live = |key: &WsKey| {
            environments
                .get(key.env)
                .is_some_and(|conn| conn.store.live().any(|workspace| workspace.id == key.id))
        };
        if self.selected.as_ref().is_some_and(|key| !live(key)) {
            self.selected = None;
            self.selected_model = None;
        }
        if self.cursor.as_ref().is_some_and(gone) {
            self.cursor = None;
        }
        let dropped: Vec<WsKey> = self
            .models
            .keys()
            .copied()
            .filter(|key| gone(key))
            .collect();
        for id in dropped {
            self.models.remove(&id);
            self.recent.forget(id);
        }
    }

    /// Selects the next or previous Workspace in the sidebar's order.
    pub(crate) fn step(&mut self, layout: &SavedLayout, forward: bool, cx: &mut Context<'_, Self>) {
        let order = sidebar::order(self.store(), &self.projects(layout), layout);
        if let Some(next) = sidebar::step(&order, self.selected(), forward) {
            self.select(next, cx);
        }
    }

    /// Selects the first Workspace that waits for the user, in the
    /// sidebar's order.
    pub(crate) fn jump_to_needs_you(&mut self, layout: &SavedLayout, cx: &mut Context<'_, Self>) {
        let waiting: Vec<WorkspaceId> = self.store().needing_you().map(|w| w.id).collect();
        let first = sidebar::order(self.store(), &self.projects(layout), layout)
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
            .or(self.selected())
            .and_then(|id| self.store().workspace(id))
            .map(|workspace| workspace.project)
            .or_else(|| self.projects(layout).first().map(AppProject::rep))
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
        self.request_in(self.environments.own_key(), work, window, cx)
    }

    /// [`Self::request`] on Environment `env`'s client.
    pub(super) fn request_in<F>(
        &self,
        env: ensemblr_core::EnvironmentId,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        if self.client_for(env).is_none() || self.io.is_none() {
            return Task::ready(false);
        }
        let answer = self.answer_in(env, work, window, cx);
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

    /// [`Self::request_in`] without the refusal's toast: the Workspace the
    /// answer changed, or why the daemon refused, for a view that says it
    /// in place. Notices are still said in `window`. The summary goes into
    /// `env`'s Store.
    pub(super) fn answer_in<F>(
        &self,
        env: ensemblr_core::EnvironmentId,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Option<WorkspaceId>, ClientError>>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.client_for(env), &self.io) else {
            return Task::ready(Err(ClientError::Disconnected));
        };
        let running = io.run(work(client.clone()));
        cx.spawn(async move |this, cx| {
            let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
            match outcome {
                Ok((summary, notices)) => {
                    let id = summary.as_ref().map(|summary| summary.id);
                    let _gone = this.update(cx, |app, cx| {
                        if let (Some(summary), Some(slot)) =
                            (summary, app.environments.slot_of(env))
                        {
                            app.changed = Some(app.fold_slot(
                                slot,
                                Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)),
                            ));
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

/// How a pump reaches its daemon.
enum Route {
    /// The own one, started when no socket answers.
    Own(Places),
    /// Another's, through a route that never starts anything.
    Dialed(Arc<dyn Dial>),
}

/// Connects, then follows every summary until nobody listens. While the
/// daemon can't be reached it tries again, waiting longer each time the
/// same reason stands ([`next_wait`]).
async fn follow_summaries(sender: UnboundedSender<Feed>, route: Route) {
    // Waiting on the daemon is cancel safe, so stop the moment nobody
    // listens rather than at the next thing to send.
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&sender, &route) => {}
    }
}

async fn pump(sender: &UnboundedSender<Feed>, route: &Route) {
    let mut wait = None;
    let mut reason = String::new();
    let (client, status, mut subscription) = loop {
        match subscribe(route).await {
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
    // Asked once. A daemon that won't say keeps what the app already knows
    // of it; it still runs, so its Workspaces are not lost to a refusal.
    if let Some(status) = status
        && sender.send(Feed::Status(status)).is_err()
    {
        return;
    }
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
    route: &Route,
) -> Result<
    (
        Client,
        Option<DaemonStatus>,
        ensemblr_client::WorkspacesSubscription,
    ),
    ClientError,
> {
    let client = match route {
        Route::Own(places) => connect_or_start(places, CLIENT_NAME, &daemon_program()).await?,
        Route::Dialed(dial) => Client::dial(Arc::clone(dial), CLIENT_NAME).await?,
    };
    let status = client.status().await.ok();
    let subscription = client.subscribe_workspaces().await?;
    Ok((client, status, subscription))
}

mod actions;
mod arrival;
mod chat;
mod create;
mod dock;
#[cfg(any(test, feature = "ui-snapshots"))]
mod fixtures;
mod switching;
#[cfg(test)]
mod tests;
mod views;
