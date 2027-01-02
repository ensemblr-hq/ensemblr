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
    Client, ClientError, DaemonStatus, Dial, Notice, ProjectInfo, WorkspaceSummary,
    WorkspacesEvent, connect_or_start, daemon_program,
};
use ensemblr_core::paths::Places;
use ensemblr_core::queue::JobOwner;
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, AppContext as _, Context, Entity, EventEmitter, Subscription, Task};

use crate::model::board::Direction;
use crate::model::chat::ChatTabs;
use crate::model::daemon_down::{DaemonDown, next_wait};
use crate::model::environment::{At, ProjectAt, SavedEnvironment, WsKey};
use crate::model::issues::IssuesModel;
use crate::model::linear::LinearModel;
use crate::model::project::{self, AppProject, ProjectKey};
use crate::model::sidebar;
use crate::model::switch::Recent;
use crate::model::work_state::{Busy, Pending, Standing, standing};
use crate::model::workspaces::{Changed, Everything, Store};
use crate::model::{Connection, View};
use crate::runtime::Io;
use crate::state::environments::add::Failure;
use crate::state::environments::{EnvironmentConn, Environments, Slot, saved};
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
#[expect(
    clippy::large_enum_variant,
    reason = "transient feed events keep subscription values inline without allocating for every update"
)]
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
    /// The unread messages agents left the user (ADR 0252).
    notifications: crate::model::notifications::Notifications,
    /// Why the last clear of a notification failed, until a list arrives.
    notification_failure: Option<String>,
    /// One connection per Environment: the own one, and each saved one
    /// (phase 19). The window-wide reads (`client`, `connection`, `store`)
    /// are the own Environment's.
    pub(super) environments: Environments,
    /// The own Environment's Fleet, and what the user waits on (phase 19,
    /// part D6).
    pub(super) fleet: crate::model::fleet::FleetModel,
    /// Every Ready Environment's summaries in one [`Store`], while more than
    /// one is Ready: what the sidebar, the Board and everything that looks a
    /// Workspace up read (phase 19). Ids are UUID v7, so nothing clashes.
    /// `None` with one, when the own Environment's Store is the whole.
    merged: Option<Store>,
    /// The Environments `merged` holds, in order.
    merged_from: Vec<ensemblr_core::EnvironmentId>,
    view: View,
    /// How many times a daemon said its Harnesses or their models changed, or
    /// was connected anew: whoever shows models asks for them again when it
    /// moves (ADR 0327).
    models_revision: u64,
    /// The view Settings or the wizard covers, which leaving them shows
    /// again (phase 15).
    under: View,
    pub(super) selected: Option<WsKey>,
    /// The Board's keyboard selection: on the Board, what commands act on.
    cursor: Option<WsKey>,
    /// What the last change did, for the views that splice their rows.
    changed: Option<Changed>,
    pub(super) io: Option<Io>,
    pub(super) updates: Option<Entity<crate::state::updates::LocalUpdates>>,
    pub(super) places: Option<Places>,
    recent: Recent,
    pub(super) models: BTreeMap<WsKey, Entity<WorkspaceModel>>,
    /// Redraws the shell when the selected Workspace's detail changes.
    selected_model: Option<Subscription>,
    /// The Environment of the selected Workspace while it is away, and the
    /// wait that then closes the Workspace (`app/away`).
    away: Option<(ensemblr_core::EnvironmentId, Task<()>)>,
    /// A test's reading of how long this computer slept, in place of
    /// `ensemblr_host::awake::slept`.
    #[cfg(test)]
    slept: Option<fn() -> std::time::Duration>,
    /// Every Workspace's chat tabs and drafts (phase 8).
    chat: ChatTabs,
    /// Weak references to Workspace tabs for command availability.
    activity_tabs: std::collections::HashMap<
        WorkspaceId,
        gpui::WeakEntity<crate::state::chat::tabs::TabsModel>,
    >,
    /// The dock of the Workspace on screen (phase 9, `app/dock.rs`).
    dock: Option<crate::model::dock::DockFacts>,
    /// The terminal an agent last asked to bring forward in each Workspace,
    /// until the dock shows it there (`app/dock.rs`).
    terminal_asks: BTreeMap<WorkspaceId, ensemblr_core::terminal::TerminalId>,
    /// How many times a Workspace was selected (`app/dock.rs`).
    visits: u64,
    /// The Issues view's accounts, rows and detail (phase 14).
    pub(super) issues: IssuesModel,
    /// Linear's own sign-in and script row.
    pub(super) linear: LinearModel,
    /// What the Secrets of each Workspace's last launch went wrong with,
    /// shown in that Workspace until the Integrations change.
    pub(super) secrets_notices: BTreeMap<WsKey, String>,
    /// The Workspaces whose Secrets notice the user dismissed: none shows
    /// there again until the app starts again.
    pub(super) secrets_dismissed: BTreeSet<WsKey>,
    /// Where the read of what each Environment declares stands, since it
    /// last connected (`state::automation_overview`).
    pub(super) overviewed:
        BTreeMap<ensemblr_core::EnvironmentId, crate::state::automation_overview::Overviewed>,
    /// Numbers the reads of what an Environment declares, so that only the
    /// one that stands is answered.
    pub(super) overview_asks: u64,
    /// The Integrations feed, once connected.
    pub(super) integrations_pump: Option<Task<()>>,
    /// The main window is the active window.
    pub(super) window_active: bool,
    /// The refresh a visible Issues view or Board gets, and which of the two
    /// it is for (`state::refresh`).
    pub(super) visible_refresh: Option<(View, Task<()>)>,
    /// The Backlog's Tracker issues (phase 14, `state::trackers`).
    pub(crate) trackers: crate::state::trackers::Trackers,
    /// The last tab and filters in Create from… for this app session.
    pub(crate) create_from: crate::model::create_from::Preferences,
    /// The Projects a new Workspace is being made in, each until its
    /// request is answered and [`create::CREATE_SPACING`] has passed: a double
    /// click on `+` makes one Workspace.
    pub(super) creating: BTreeSet<ProjectAt>,
    /// The Environment switches under way or just failed, by Workspace
    /// (`app/switching`).
    switching: BTreeMap<WorkspaceId, crate::model::environment_picker::Switching>,
    /// What the Workspaces made here were made from, and the Tracker issue
    /// of those made from one, for a switch to ask the other Environment
    /// for the same.
    sources: BTreeMap<
        WorkspaceId,
        (
            ensemblr_client::NewWorkspace,
            Option<Box<ensemblr_core::integrations::TrackerIssue>>,
        ),
    >,
    /// The lock of each repository being cloned to an Environment
    /// (`app/place`).
    clone_locks: place::CloneLocks,
    /// The work of each switch, and whether the user cancelled it: the
    /// work runs on until it ends, so its result still lands.
    switch_tasks: BTreeMap<WorkspaceId, (Task<()>, Arc<std::sync::atomic::AtomicBool>)>,
    /// Each Workspace a switch made again, by the id it had: the views
    /// that showed it carry on with the new one (`app/switching`).
    successors: BTreeMap<WorkspaceId, WorkspaceId>,
    /// The Moves to another Environment that run or wait (`state::moving`).
    pub(super) moves: crate::state::moving::Moves,
    /// The Project History shows the archive of, from its header's menu;
    /// `None` for every Project's.
    history_project: Option<ProjectAt>,
    /// The rows History has ticked, as its view last said.
    history_ticked: Vec<WorkspaceId>,
    /// The Workspaces the user confirmed an archive, a restore or a delete
    /// of, until the daemon answers (`model::work_state`).
    pending: Pending,
    /// How many attachments are on their way into each Workspace's worktree,
    /// whichever composer asked, one since gone included (`app/switching`).
    storing: BTreeMap<WorkspaceId, usize>,
    /// How long the app waits for what may never come.
    pub(crate) limits: Limits,
}

/// How long the app waits for what may never come. The tests raise each, since
/// a busy machine can run into it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    /// For an Environment to say which of its Projects take an issue.
    pub(crate) issue_takers: std::time::Duration,
}

impl Default for Limits {
    /// The limits the app ships with.
    fn default() -> Self {
        Self {
            issue_takers: std::time::Duration::from_secs(3),
        }
    }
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
    /// Loads the list at `places` and saves any startup repair. Returns the
    /// state following each daemon's summaries on `io` and notifying through `cx`.
    pub(crate) fn connect(io: &Io, places: Places, cx: &mut Context<'_, Self>) -> Self {
        let file = saved::file(&places);
        let list = saved::load(&file);
        let repaired = saved::repair(&list);
        if repaired != list
            && let Err(error) = saved::save(&file, &repaired)
        {
            tracing::warn!(%error, "couldn't write the repaired Environments list");
        }
        Self::connect_with(io, places, &repaired, cx)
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
            ..Self::default()
        };
        // Each saved Environment asks for its passwords through the app's
        // askpass, which needs the places the state now holds.
        state.environments.others = saved
            .iter()
            .map(|saved| EnvironmentConn::saved(saved.id, saved.name.clone(), saved.reach()))
            .collect();
        let places: Vec<usize> = (0..saved.len()).collect();
        state.dial_entries(&places, cx);
        state.follow_slot(Slot::Own, cx);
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
    pub(crate) fn connection(&self) -> Connection {
        if self.environments.ready().next().is_some() {
            Connection::Ready
        } else {
            self.environments.own.connection
        }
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

    /// This Machine's own summaries: what its daemon runs and can stop.
    pub(crate) const fn own_store(&self) -> &Store {
        &self.environments.own.store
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

    /// The Store of the Environment `env`, while the app knows it.
    pub(crate) fn store_for(&self, env: ensemblr_core::EnvironmentId) -> Option<&Store> {
        self.environments.get(env).map(|conn| &conn.store)
    }

    /// Loses the connection to `env`, keeping what its Store last heard.
    #[cfg(test)]
    pub(crate) fn lose_environment(
        &mut self,
        env: ensemblr_core::EnvironmentId,
        cx: &mut Context<'_, Self>,
    ) {
        let slot = self.environments.slot_of(env);
        if let Some(conn) = slot.and_then(|slot| self.environments.slot_mut(slot)) {
            conn.connection = Connection::Unreachable;
        }
        self.environments_changed();
        cx.notify();
    }

    /// `project` as the shown Stores hold it, else as its own Environment's
    /// Store does, which keeps it while that Environment is away.
    pub(crate) fn retained_project(&self, project: ProjectId) -> Option<&ProjectInfo> {
        self.store().project(project).or_else(|| {
            self.store_for(self.project_key(project).env)?
                .project(project)
        })
    }

    /// The client of the Environment `env`, while it is connected.
    pub(crate) fn client_for(&self, env: ensemblr_core::EnvironmentId) -> Option<&Client> {
        self.environments.client(env)
    }

    /// Moves whenever the models a daemon offers may have changed.
    pub(crate) const fn models_revision(&self) -> u64 {
        self.models_revision
    }

    /// Every Ready Environment's client.
    pub(crate) fn ready_clients(&self) -> Vec<(ensemblr_core::EnvironmentId, Client)> {
        self.environments
            .ready_clients()
            .map(|(env, client)| (env, client.clone()))
            .collect()
    }

    /// The client of the Environment that holds `key`.
    pub(crate) fn client_of(&self, key: WsKey) -> Option<&Client> {
        self.client_for(key.env)
    }

    /// The client of the Environment that holds `workspace`: its Sessions
    /// live there, so a timeline or a Session's request goes to it, not to
    /// the own Environment's daemon, which knows none of them.
    pub(crate) fn client_of_workspace(&self, workspace: WorkspaceId) -> Option<&Client> {
        self.client_of(self.key(workspace))
    }

    /// Whether the Environment that holds `workspace` follows its daemon. While
    /// it doesn't, after a sleep say, its Sessions are missing from the
    /// Store, not gone.
    pub(crate) fn holder_ready(&self, workspace: WorkspaceId) -> bool {
        self.environments
            .get(self.key(workspace).env)
            .is_some_and(EnvironmentConn::is_ready)
    }

    /// The client of the Environment that holds `session`'s Workspace; the
    /// own for a Session the app doesn't know yet.
    pub(crate) fn client_of_session(&self, session: ensemblr_core::SessionId) -> Option<&Client> {
        self.store().sessions.get(&session).map_or_else(
            || self.client(),
            |summary| self.client_of_workspace(summary.workspace),
        )
    }

    /// What stands in for a picked copy when its Environment drops out:
    /// `project` while a listed Store holds it, else a connected clone of
    /// the same `origin`.
    ///
    /// Returns `None` for a Project with no `origin`, and when no connected
    /// Environment has its repository.
    pub(crate) fn connected_copy(&self, project: ProjectId) -> Option<ProjectId> {
        if self.store().project(project).is_some() {
            return Some(project);
        }
        let origin = self
            .environments
            .all()
            .filter(|(_, conn)| conn.duplicate_of.is_none())
            .find_map(|(_, conn)| conn.store.project(project))?
            .origin
            .clone()?;
        let key = ProjectKey::Origin(origin);
        project::merge(self.project_stores())
            .into_iter()
            .find(|held| held.key == key)
            .map(|held| held.rep())
    }

    /// The client of the Environment that holds `project`: the one whose
    /// Store lists it; none while no Store does, so a request about a
    /// Project gone from view never lands on this Machine's daemon instead
    /// (ADR 0189).
    pub(crate) fn client_of_project(&self, project: ProjectId) -> Option<&Client> {
        let (_, conn) = self.environments.all().find(|(_, conn)| {
            conn.duplicate_of.is_none() && conn.store.project(project).is_some()
        })?;
        self.client_for(conn.id.unwrap_or_else(|| self.environments.own_key()))
    }

    /// The client of the Environment whose compute queue holds a job of
    /// `owner`: its Workspace's, or its Project's for an automation's job.
    pub(crate) fn client_of_owner(&self, owner: &JobOwner) -> Option<&Client> {
        match owner {
            JobOwner::Workspace { workspace } => self.client_of_workspace(*workspace),
            JobOwner::Automation { project, .. } => self.client_of_project(*project),
        }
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
    /// the selected one elsewhere; only a live one. Nothing under Issues,
    /// Settings or the wizard is acted on.
    pub(crate) fn target(&self) -> Option<WorkspaceId> {
        let target = match self.view {
            View::Board => self.cursor(),
            View::Workspace | View::History => self.selected(),
            View::Issues | View::Settings(_) | View::Onboarding => None,
        };
        target.filter(|id| self.store().live().any(|workspace| workspace.id == *id))
    }

    /// Returns where `workspace` stands: busy while the daemon works on it or
    /// the user's request is on its way, missing without its worktree.
    pub(crate) fn standing(&self, workspace: WorkspaceId) -> Standing {
        self.store()
            .workspace(workspace)
            .map_or(Standing::Ready, |summary| self.standing_of(summary))
    }

    /// [`Self::standing`] of the Workspace `summary` is of.
    fn standing_of(&self, summary: &WorkspaceSummary) -> Standing {
        let moving = self
            .moves
            .runs(self.key(summary.id))
            .then_some(Busy::Moving);
        standing(
            summary.state,
            moving.or(self.pending.get(self.key(summary.id))),
        )
    }

    /// Returns every busy Workspace, live or archived, and what it waits for.
    pub(crate) fn busy_workspaces(&self) -> BTreeMap<WorkspaceId, Busy> {
        self.store()
            .workspaces()
            .filter_map(|summary| Some((summary.id, self.standing_of(summary).busy()?)))
            .collect()
    }

    /// Holds `workspace` busy with `busy` until the daemon that holds it
    /// answers `work`, saying a refusal in `window`. `cx` sends it. The task
    /// resolves to whether the request succeeded.
    fn held<F>(
        &mut self,
        workspace: WorkspaceId,
        busy: Busy,
        work: impl FnOnce(Client) -> F,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool>
    where
        F: Future<Output = Result<Answer, ClientError>> + Send + 'static,
    {
        let key = self.key(workspace);
        self.pending.hold(key, busy);
        cx.notify();
        let answer = self.request_on(workspace, work, window, cx);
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
        self.visits += 1;
        self.view = View::Workspace;
        self.end_left_link();
        self.sync_visible_refresh(cx);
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
        self.watch_away(cx);
        cx.notify();
    }

    /// Moves the Board's selection to `workspace`; a Workspace card takes
    /// the selection from a Tracker issue.
    pub(crate) fn set_cursor(
        &mut self,
        workspace: Option<WorkspaceId>,
        cx: &mut Context<'_, Self>,
    ) {
        let workspace = workspace.map(|id| self.key(id));
        if self.cursor != workspace {
            self.cursor = workspace;
            if workspace.is_some() {
                self.trackers.backlog.selected = None;
            }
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
        self.disconnect_updates(cx);
        cx.notify();
        self.follow(cx);
    }

    /// Selects the next Workspace in the sidebar's order as `layout` has it,
    /// or the previous one when `forward` is false, and shows it through `cx`.
    pub(crate) fn step(&mut self, layout: &SavedLayout, forward: bool, cx: &mut Context<'_, Self>) {
        let order = sidebar::order(self.store(), &self.projects(layout), layout);
        if let Some(next) = crate::model::step(&order, self.selected(), forward) {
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
/// same reason stands ([`next_wait`]). A daemon on another version is
/// asked again too, as is one whose subscription ended: the other Machine
/// may be updated, or its daemon restarted, while the app runs. A daemon
/// that refused this app because an agent started it (ADR 0237) is never
/// asked again: the app quits on that refusal. Each change goes to `sender`,
/// from the daemon `route` reaches.
///
/// # Remarks
///
/// Waiting on the daemon is cancel safe, so this stops the moment nobody
/// listens rather than at the next thing to send.
async fn follow_summaries(sender: UnboundedSender<Feed>, route: Route) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&sender, &route) => {}
    }
}

/// [`follow_summaries`]' loop over `route`, until `sender` closes. A wake cuts
/// the wait between two tries short and starts the waits over, one that fell
/// into the try before it too: how long the same reason stood before the sleep
/// says nothing about the network now.
async fn pump(sender: &UnboundedSender<Feed>, route: &Route) {
    let mut wait = None;
    let mut reason = String::new();
    loop {
        let since = ensemblr_host::awake::slept();
        let error = match subscribe(route).await {
            Ok(connected) => {
                (wait, reason) = (None, String::new());
                match follow(sender, connected).await {
                    Some(error) => error,
                    None => return,
                }
            }
            Err(error) => error,
        };
        let said = error.to_string();
        let next = next_wait(wait, said == reason);
        (wait, reason) = (Some(next), said);
        let refused_for_good = matches!(error, ClientError::AgentProcess);
        if sender.send(Feed::Failed(error)).is_err() || refused_for_good {
            return;
        }
        if ensemblr_host::awake::rest(next, since).await {
            (wait, reason) = (None, String::new());
        }
    }
}

/// Sends what a fresh subscription starts from, then every change, until
/// it fails (the error) or nobody listens (`None`).
async fn follow(
    sender: &UnboundedSender<Feed>,
    (client, status, mut subscription): (
        Client,
        Option<DaemonStatus>,
        ensemblr_client::WorkspacesSubscription,
    ),
) -> Option<ClientError> {
    // Asked once. A daemon that won't say keeps what the app already knows
    // of it; it still runs, so its Workspaces are not lost to a refusal.
    if let Some(status) = status
        && sender.send(Feed::Status(status)).is_err()
    {
        return None;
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
        return None;
    }
    loop {
        match subscription.next().await {
            Ok(event) => {
                if sender.send(Feed::Event(event)).is_err() {
                    return None;
                }
            }
            Err(error) => return Some(error),
        }
    }
}

/// Connects to `route` and returns the client, optional daemon status, and Workspace subscription.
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
mod away;
mod chat;
mod create;
mod dock;
#[cfg(any(test, feature = "ui-snapshots"))]
mod fixtures;
mod fold;
mod notifications;
mod place;
mod removal;
mod request;
mod switching;
#[cfg(test)]
pub(crate) mod tests;
mod views;
pub(crate) mod worktrees;
