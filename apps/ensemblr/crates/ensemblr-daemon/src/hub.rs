//! The hub: every subscriber, and the latest summary and detail of every
//! Workspace (ADR 0108). The lifecycle and the change stats put facts in;
//! the hub merges them and pushes each subscriber at most one update per
//! Workspace per frame, keeping the latest when a client's queue is full
//! (phase 4, Builder D).
//!
//! A change only marks what it touched as dirty for each subscriber. A
//! flush, at most once per [`FRAME`], sends each subscriber the state of
//! what is dirty for it as it is then, so a burst of changes costs one
//! update. A subscriber whose queue is full keeps what is dirty for the
//! next flush, which comes a frame later while anyone is behind; one whose
//! client has gone gets nothing more.
//!
//! Sessions (phase 5) publish through their own feeds ([`sessions`]): the
//! hub registers each and sends every summaries subscriber the latest
//! summary of each Session that changed, in one `SessionsChanged` per
//! frame. Only a Session's own subscribers get its changes.
//!
//! Phase 6 adds each Workspace's [`Activity`], folded from its Sessions'
//! summaries as they go out and kept with its facts like its changes, and
//! the Harnesses' readiness, which summaries subscribers get as
//! `HarnessesChanged`. A change of nothing but a last line or the context
//! reaches summaries subscribers at most once per [`QUIET`], four times a
//! second, and so does the Activity's last line; a state change goes the
//! next frame. The Activity is status, so it goes to summaries
//! subscribers only: a detail follower reads it with its next detail.
//!
//! A flush is planned for the earliest moment something waiting may go: a
//! frame after the last flush, or the next quiet moment if only quiet
//! changes wait. A sooner need plans a sooner flush, and the later plan
//! does nothing when it wakes.

mod activity;
pub(crate) mod sessions;
mod terminals;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_core::activity::Activity;
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{
    AutomationHost, AutomationList, AutomationUpdate, ChangeTotals, Dock, FileChange, HarnessInfo,
    ProjectInfo, RequestId, SessionSummary, Update, WatchState, WorkspaceDetail, WorkspaceSummary,
};
use tokio::runtime::Handle;
use tokio::time::Instant;

use crate::outbox::{ConnectionId, Delivery, Subscriber};
use sessions::SessionFeed;

/// The shortest time between two flushes, for every feed: the Workspace
/// feeds here and the Session feeds (phase 5). 8 ms keeps a delta's wait
/// for its frame well inside ADR 0108's 20 ms p99, and is still at most
/// one update per frame at 120 Hz.
pub(crate) const FRAME: Duration = Duration::from_millis(8);

/// The shortest time between two flushes of quiet Session changes: a last
/// line or the context (phase 6).
pub(crate) const QUIET: Duration = Duration::from_millis(250);

/// The most changed files one Workspace detail carries, so a huge worktree
/// can't push a detail past the wire's frame limit.
pub(crate) const MOST_DETAIL_FILES: usize = 500;

/// Subscribers and what they follow. Cheap to clone: clones share it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Hub {
    state: Arc<Mutex<State>>,
    /// The runtime it was made on, so a change from a thread outside it (a
    /// terminal's status) still plans its flush.
    runtime: Option<Handle>,
}

#[derive(Debug, Default)]
struct State {
    projects: BTreeMap<ProjectId, ProjectInfo>,
    workspaces: HashMap<WorkspaceId, Facts>,
    summaries: Vec<Summaries>,
    followers: Vec<Follower>,
    /// Every Session's feed.
    sessions: HashMap<SessionId, Arc<SessionFeed>>,
    /// Every Harness, as the daemon last probed it.
    harnesses: Vec<HarnessInfo>,
    /// The Sessions whose summary goes out the next frame.
    loud: BTreeSet<SessionId>,
    /// The Sessions whose summary changed only quietly: they go out with
    /// the next quiet flush.
    quiet: BTreeSet<SessionId>,
    /// When quiet changes last went out.
    last_quiet: Option<Instant>,
    /// When the planned flush runs, and its plan's number.
    planned: Option<(Instant, u64)>,
    /// The last plan's number.
    plans: u64,
    last_flush: Option<Instant>,
}

/// What the hub knows of one Workspace.
#[derive(Debug, Default)]
struct Facts {
    /// The lifecycle's view, without the three fields below.
    lifecycle: Option<WorkspaceDetail>,
    changes: Option<ChangeTotals>,
    files: Vec<FileChange>,
    watch: WatchState,
    /// Its agents, folded from its Sessions.
    activity: Activity,
    /// The newest unread Concierge fallback message.
    notification: Option<String>,
    /// Its pull request's pill (phase 10).
    pr: Option<PrPill>,
    /// Its pull request's number.
    pr_number: Option<u64>,
    /// Its dock: its terminals' status lines (phase 9).
    dock: Dock,
    /// Its Sessions, the one whose summary changed last at the end.
    sessions: Vec<SessionId>,
}

impl Facts {
    fn summary(&self) -> Option<WorkspaceSummary> {
        let mut summary = self.lifecycle.as_ref()?.summary.clone();
        summary.changes = self.changes;
        summary.activity.clone_from(&self.activity);
        summary.pr = self.pr;
        summary.pr_number = self.pr_number;
        summary.running = terminals::running(&self.dock);
        Some(summary)
    }

    fn detail(&self) -> Option<WorkspaceDetail> {
        let mut detail = self.lifecycle.clone()?;
        detail.summary.changes = self.changes;
        detail.summary.activity.clone_from(&self.activity);
        detail.summary.pr = self.pr;
        detail.summary.pr_number = self.pr_number;
        detail.summary.running = terminals::running(&self.dock);
        // The summary's `changes.files` still counts them all, so a client
        // tells a cut list from a whole one by comparing the two.
        detail.files = self.files.iter().take(MOST_DETAIL_FILES).cloned().collect();
        detail.watch = self.watch;
        detail.dock.clone_from(&self.dock);
        Some(detail)
    }
}

/// What a summaries subscriber has yet to hear about. Projects sort first,
/// so a client hears of a Project before its Workspaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Project(ProjectId),
    Workspace(WorkspaceId),
}

/// A subscriber to every summary.
#[derive(Debug)]
struct Summaries {
    subscriber: Subscriber,
    dirty: BTreeSet<Key>,
    /// The Sessions whose summary it has yet to hear.
    sessions: BTreeSet<SessionId>,
    /// It has yet to hear the Harnesses changed.
    harnesses: bool,
    /// It has yet to hear the Fleet's list changed.
    fleet: bool,
    /// The newest automations of each Project it has yet to hear, by
    /// Project: a newer list replaces an older one it never got.
    automations: BTreeMap<ProjectId, AutomationList>,
    /// Who runs automations, until it has heard.
    host: Option<AutomationHost>,
}

/// A subscriber to one Workspace's detail.
#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    workspace: WorkspaceId,
    dirty: bool,
    /// It has heard the Workspace was removed, or its client has gone: it
    /// gets nothing more, and stays until it unsubscribes or disconnects,
    /// so the Workspace closes then.
    done: bool,
}

impl State {
    /// Marks `workspace` dirty for its detail followers, and for every
    /// summaries subscriber when `summary` says its summary changed.
    fn workspace_changed(&mut self, workspace: WorkspaceId, summary: bool) {
        if summary {
            self.dirty(Key::Workspace(workspace));
        }
        self.followers
            .iter_mut()
            .filter(|follower| follower.workspace == workspace && !follower.done)
            .for_each(|follower| follower.dirty = true);
    }

    fn dirty(&mut self, key: Key) {
        for subscriber in &mut self.summaries {
            subscriber.dirty.insert(key);
        }
    }

    /// `session`'s summary goes out the next frame.
    fn session_loud(&mut self, session: SessionId) {
        self.quiet.remove(&session);
        self.loud.insert(session);
        self.changed_last(session);
    }

    /// Whether anything waits that goes the next frame.
    fn backlog(&self) -> bool {
        !self.loud.is_empty()
            || self.summaries.iter().any(|subscriber| {
                !subscriber.dirty.is_empty()
                    || !subscriber.sessions.is_empty()
                    || subscriber.harnesses
                    || subscriber.fleet
                    || !subscriber.automations.is_empty()
                    || subscriber.host.is_some()
            })
            || self
                .followers
                .iter()
                .any(|follower| follower.dirty && !follower.done)
    }

    /// The earliest moment a flush may send what waits, if anything does.
    fn next_flush(&self) -> Option<Instant> {
        let now = Instant::now();
        let frame = self.last_flush.map_or(now, |last| last + FRAME);
        if self.backlog() {
            return Some(frame);
        }
        let quiet = self.last_quiet.map_or(now, |last| last + QUIET);
        (!self.quiet.is_empty()).then(|| frame.max(quiet))
    }

    /// The Sessions due to go out now, every subscriber told of them; the
    /// quiet ones only once [`QUIET`] has passed since they last went.
    fn due(&mut self, now: Instant) -> BTreeSet<SessionId> {
        let mut due = std::mem::take(&mut self.loud);
        if !self.quiet.is_empty() && self.last_quiet.is_none_or(|last| now >= last + QUIET) {
            due.append(&mut self.quiet);
            self.last_quiet = Some(now);
        }
        for subscriber in &mut self.summaries {
            subscriber.sessions.extend(due.iter().copied());
        }
        due
    }
}

impl Hub {
    /// No subscribers, nothing known.
    pub(crate) fn new() -> Self {
        Self {
            state: Arc::default(),
            runtime: Handle::try_current().ok(),
        }
    }

    /// The lifecycle's view of a Workspace, after any change to its record,
    /// state, setup or settings. The hub keeps the `summary.changes`,
    /// `files`, `watch` and `dock` it was given by [`Hub::put_changes`],
    /// [`Hub::put_watch`] and [`Hub::put_dock`], and the
    /// `summary.activity` it folds, whatever `detail` says.
    pub(crate) fn put_workspace(&self, mut detail: WorkspaceDetail) {
        detail.summary.changes = None;
        detail.summary.activity = Activity::default();
        detail.summary.pr = None;
        detail.summary.pr_number = None;
        detail.files = Vec::new();
        detail.watch = WatchState::Closed;
        detail.dock = Dock::default();
        let workspace = detail.summary.id;
        self.change(|state| {
            let facts = state.workspaces.entry(workspace).or_default();
            if facts.lifecycle.as_ref() == Some(&detail) {
                return;
            }
            let summary = facts.lifecycle.as_ref().map(|old| &old.summary) != Some(&detail.summary);
            facts.lifecycle = Some(detail);
            state.workspace_changed(workspace, summary);
        });
    }

    /// A Workspace was deleted, and its Sessions' feeds with it.
    pub(crate) fn remove_workspace(&self, workspace: WorkspaceId) {
        self.change(|state| {
            state
                .sessions
                .retain(|_, feed| feed.workspace() != workspace);
            if state.workspaces.remove(&workspace).is_some() {
                state.workspace_changed(workspace, true);
            }
        });
    }

    /// A Project was added or changed.
    pub(crate) fn put_project(&self, project: ProjectInfo) {
        self.change(|state| {
            if state.projects.get(&project.id) != Some(&project) {
                let key = Key::Project(project.id);
                state.projects.insert(project.id, project);
                state.dirty(key);
            }
        });
    }

    /// A Project was removed.
    pub(crate) fn remove_project(&self, project: ProjectId) {
        self.change(|state| {
            if state.projects.remove(&project).is_some() {
                state.dirty(Key::Project(project));
            }
        });
    }

    /// A Workspace's changes, as the change stats worked them out.
    pub(crate) fn put_changes(
        &self,
        workspace: WorkspaceId,
        totals: ChangeTotals,
        files: Vec<FileChange>,
    ) {
        self.change(|state| {
            let facts = state.workspaces.entry(workspace).or_default();
            let summary = facts.changes != Some(totals);
            if !summary && facts.files == files {
                return;
            }
            facts.changes = Some(totals);
            facts.files = files;
            if facts.lifecycle.is_some() {
                state.workspace_changed(workspace, summary);
            }
        });
    }

    /// Whether a Workspace's files are watched.
    pub(crate) fn put_watch(&self, workspace: WorkspaceId, watch: WatchState) {
        self.change(|state| {
            let facts = state.workspaces.entry(workspace).or_default();
            if facts.watch != watch {
                facts.watch = watch;
                if facts.lifecycle.is_some() {
                    state.workspace_changed(workspace, false);
                }
            }
        });
    }

    /// A Workspace's pull request's pill and number (phase 10's PR monitor
    /// puts them): every summaries subscriber hears of a change.
    pub(crate) fn put_pr(&self, workspace: WorkspaceId, pr: Option<PrPill>, number: Option<u64>) {
        self.change(|state| {
            let facts = state.workspaces.entry(workspace).or_default();
            if facts.pr != pr || facts.pr_number != number {
                facts.pr = pr;
                facts.pr_number = number;
                if facts.lifecycle.is_some() {
                    state.workspace_changed(workspace, true);
                }
            }
        });
    }

    /// A Workspace's pull request's pill, for answers the lifecycle builds.
    pub(crate) fn pr(&self, workspace: WorkspaceId) -> Option<PrPill> {
        self.lock()
            .workspaces
            .get(&workspace)
            .and_then(|facts| facts.pr)
    }

    /// A Workspace's pull request's number, for answers the lifecycle
    /// builds.
    pub(crate) fn pr_number(&self, workspace: WorkspaceId) -> Option<u64> {
        self.lock()
            .workspaces
            .get(&workspace)
            .and_then(|facts| facts.pr_number)
    }

    /// A Workspace's agents, folded from its Sessions' summaries, for
    /// answers the lifecycle builds. Idle until a Session of it changes.
    pub(crate) fn activity(&self, workspace: WorkspaceId) -> Activity {
        self.lock()
            .workspaces
            .get(&workspace)
            .map(|facts| facts.activity.clone())
            .unwrap_or_default()
    }

    /// Replaces `workspace`'s unread notification message and republishes its Activity.
    /// `None` clears the notification mark; the output is a scheduled summary update.
    pub(crate) fn put_notification(&self, workspace: WorkspaceId, message: Option<String>) {
        self.change(|state| {
            state.workspaces.entry(workspace).or_default().notification = message;
            state.refold(workspace);
            state.workspace_changed(workspace, true);
        });
    }

    /// Every Harness, as the daemon last probed it.
    pub(crate) fn harnesses(&self) -> Vec<HarnessInfo> {
        self.lock().harnesses.clone()
    }

    /// The Harnesses after a probe. Every summaries subscriber hears of
    /// them when they differ.
    pub(crate) fn put_harnesses(&self, harnesses: Vec<HarnessInfo>) {
        self.change(|state| {
            if state.harnesses != harnesses {
                state.harnesses = harnesses;
                for subscriber in &mut state.summaries {
                    subscriber.harnesses = true;
                }
            }
        });
    }

    /// Who runs automations may have changed: every summaries subscriber hears
    /// `host`, and one that is behind hears only the last.
    pub(crate) fn automation_host(&self, host: &AutomationHost) {
        self.change(|state| {
            for subscriber in &mut state.summaries {
                subscriber.host = Some(host.clone());
            }
        });
    }

    /// A Project's automations changed: every summaries subscriber hears the
    /// newest list of them, and a subscriber that is behind hears only the
    /// last one.
    pub(crate) fn automations_changed(&self, list: &AutomationList) {
        self.change(|state| {
            for subscriber in &mut state.summaries {
                subscriber.automations.insert(list.project, list.clone());
            }
        });
    }

    /// The Fleet's list changed, by a request or by gossip: every summaries
    /// subscriber hears of it and asks for the Fleet again.
    pub(crate) fn fleet_changed(&self) {
        self.change(|state| {
            for subscriber in &mut state.summaries {
                subscriber.fleet = true;
            }
        });
    }

    /// A Workspace's latest changes, for answers the lifecycle builds.
    pub(crate) fn changes(&self, workspace: WorkspaceId) -> Option<ChangeTotals> {
        self.lock()
            .workspaces
            .get(&workspace)
            .and_then(|facts| facts.changes)
    }

    /// Every Workspace as the hub has it, for a new summaries subscriber.
    pub(crate) fn summaries(&self) -> Vec<WorkspaceSummary> {
        summaries(&self.lock())
    }

    /// A Session opened, or was found recorded as the daemon started.
    pub(crate) fn put_session(&self, feed: Arc<SessionFeed>) {
        self.change(|state| {
            let session = feed.id();
            state.sessions.insert(session, feed);
            state.session_loud(session);
        });
    }

    /// A Session's summary changed, its state or anything else that goes
    /// the next frame; its feed tells the hub once until the hub reads it
    /// again.
    pub(crate) fn session_changed(&self, session: SessionId) {
        self.change(|state| state.session_loud(session));
    }

    /// A Session's summary changed only in its last line or context: it
    /// goes with the next quiet flush, unless something louder
    /// sends it sooner.
    pub(crate) fn session_quietly_changed(&self, session: SessionId) {
        self.change(|state| {
            if !state.loud.contains(&session) {
                state.quiet.insert(session);
            }
            state.changed_last(session);
        });
    }

    /// `session`'s feed.
    pub(crate) fn session(&self, session: SessionId) -> Option<Arc<SessionFeed>> {
        self.lock().sessions.get(&session).cloned()
    }

    /// Every Session's feed.
    pub(crate) fn session_feeds(&self) -> Vec<Arc<SessionFeed>> {
        self.lock().sessions.values().cloned().collect()
    }

    /// Adds a subscriber to every summary. Answers what it starts from:
    /// every Project, every Workspace and every Session.
    pub(crate) fn subscribe_summaries(
        &self,
        subscriber: Subscriber,
    ) -> (Vec<ProjectInfo>, Vec<WorkspaceSummary>, Vec<SessionSummary>) {
        let mut state = self.lock();
        let projects = state.projects.values().cloned().collect();
        let workspaces = summaries(&state);
        let mut sessions: Vec<_> = state
            .sessions
            .values()
            .map(|feed| feed.read_summary())
            .collect();
        sessions.sort_unstable_by_key(|summary| summary.id);
        state.summaries.push(Summaries {
            subscriber,
            dirty: BTreeSet::new(),
            sessions: BTreeSet::new(),
            harnesses: false,
            fleet: false,
            automations: BTreeMap::new(),
            host: None,
        });
        (projects, workspaces, sessions)
    }

    /// Adds a subscriber to `workspace`'s detail. Answers the detail it
    /// starts from, and whether it is the Workspace's first; nothing for a
    /// Workspace the hub doesn't know.
    pub(crate) fn subscribe_detail(
        &self,
        workspace: WorkspaceId,
        subscriber: Subscriber,
    ) -> Option<(WorkspaceDetail, bool)> {
        let mut state = self.lock();
        let detail = state.workspaces.get(&workspace)?.detail()?;
        let first = !state
            .followers
            .iter()
            .any(|follower| follower.workspace == workspace);
        state.followers.push(Follower {
            subscriber,
            workspace,
            dirty: false,
            done: false,
        });
        Some((detail, first))
    }

    /// Whether anyone follows `workspace`'s detail.
    pub(crate) fn followed(&self, workspace: WorkspaceId) -> bool {
        self.lock()
            .followers
            .iter()
            .any(|follower| follower.workspace == workspace)
    }

    /// Ends `subscription` on `connection`. Answers the Workspaces nobody
    /// follows any more, or nothing if there was no such subscription.
    pub(crate) fn unsubscribe(
        &self,
        connection: ConnectionId,
        subscription: RequestId,
    ) -> Option<Vec<WorkspaceId>> {
        let (found, unfollowed) = self.leave(|subscriber| subscriber.is(connection, subscription));
        found.then_some(unfollowed)
    }

    /// Ends every subscription of `connection`. Answers the Workspaces
    /// nobody follows any more.
    pub(crate) fn disconnected(&self, connection: ConnectionId) -> Vec<WorkspaceId> {
        self.leave(|subscriber| subscriber.connection() == connection)
            .1
    }

    fn leave(&self, leaving: impl Fn(&Subscriber) -> bool) -> (bool, Vec<WorkspaceId>) {
        let mut state = self.lock();
        let before = state.summaries.len() + state.followers.len();
        state
            .summaries
            .retain(|subscriber| !leaving(&subscriber.subscriber));
        let mut left = Vec::new();
        state.followers.retain(|follower| {
            let stays = !leaving(&follower.subscriber);
            if !stays {
                left.push(follower.workspace);
            }
            stays
        });
        let found = before != state.summaries.len() + state.followers.len();
        left.sort_unstable();
        left.dedup();
        left.retain(|workspace| {
            !state
                .followers
                .iter()
                .any(|follower| follower.workspace == *workspace)
        });
        (found, left)
    }

    /// Sends every subscriber what is dirty for it, as it is now: first the
    /// Sessions due go to every summaries subscriber, and the Workspaces
    /// they belong to fold their Activity again.
    pub(crate) fn flush(&self) {
        let mut guard = self.lock();
        let state = &mut *guard;
        let now = Instant::now();
        state.planned = None;
        state.last_flush = Some(now);
        let due = state.due(now);
        state.fold_activities(&due);
        let projects = &state.projects;
        let workspaces = &state.workspaces;
        let sessions = &state.sessions;
        let harnesses = &state.harnesses;
        state.summaries.retain_mut(|subscriber| {
            send_summaries(subscriber, projects, workspaces)
                && send_harnesses(subscriber, harnesses)
                && send_fleet(subscriber)
                && send_automations(subscriber)
                && send_host(subscriber)
                && send_sessions(subscriber, sessions)
        });
        for follower in &mut state.followers {
            if follower.dirty && !follower.done {
                send_detail(follower, workspaces);
            }
        }
        self.schedule(state);
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.lock();
        change(&mut state);
        self.schedule(&mut state);
    }

    /// Plans a flush for the earliest moment what waits may go, unless one
    /// is planned by then. A hub made outside a runtime has no clients, and
    /// tests flush by hand.
    fn schedule(&self, state: &mut State) {
        let Some(at) = state.next_flush() else {
            return;
        };
        if state.planned.is_some_and(|(planned, _)| planned <= at) {
            return;
        }
        let Some(runtime) = Handle::try_current().ok().or_else(|| self.runtime.clone()) else {
            return;
        };
        state.plans += 1;
        let plan = state.plans;
        state.planned = Some((at, plan));
        let hub = self.clone();
        runtime.spawn(async move {
            tokio::time::sleep_until(at).await;
            hub.flush_planned(plan);
        });
    }

    /// Flushes if plan `plan` is still the one planned; a sooner plan, or a
    /// flush by hand, took its place otherwise.
    fn flush_planned(&self, plan: u64) {
        let current = self.lock().planned.map(|(_, current)| current);
        if current == Some(plan) {
            self.flush();
        }
    }
}

fn summaries(state: &State) -> Vec<WorkspaceSummary> {
    let mut summaries: Vec<WorkspaceSummary> = state
        .workspaces
        .values()
        .filter_map(Facts::summary)
        .collect();
    summaries.sort_unstable_by_key(|summary| summary.id);
    summaries
}

/// Sends `subscriber` what is dirty for it, in order, until its queue is
/// full. Answers whether to keep it.
fn send_summaries(
    subscriber: &mut Summaries,
    projects: &BTreeMap<ProjectId, ProjectInfo>,
    workspaces: &HashMap<WorkspaceId, Facts>,
) -> bool {
    while let Some(&key) = subscriber.dirty.first() {
        let update = match key {
            Key::Project(project) => {
                projects
                    .get(&project)
                    .map_or(Update::ProjectRemoved { project }, |project| {
                        Update::ProjectChanged {
                            project: project.clone(),
                        }
                    })
            }
            Key::Workspace(workspace) => {
                workspaces.get(&workspace).and_then(Facts::summary).map_or(
                    Update::WorkspaceRemoved { workspace },
                    |summary| Update::WorkspaceChanged {
                        summary: Box::new(summary),
                    },
                )
            }
        };
        match subscriber.subscriber.send(update) {
            Delivery::Sent => {
                subscriber.dirty.remove(&key);
            }
            Delivery::Full => return true,
            Delivery::Closed => return false,
        }
    }
    true
}

/// Sends `subscriber` the Harnesses if they changed since it last heard.
/// Answers whether to keep it.
fn send_harnesses(subscriber: &mut Summaries, harnesses: &[HarnessInfo]) -> bool {
    if !subscriber.harnesses || !subscriber.dirty.is_empty() {
        return true;
    }
    let update = Update::HarnessesChanged {
        harnesses: harnesses.to_vec(),
    };
    match subscriber.subscriber.send(update) {
        Delivery::Sent => {
            subscriber.harnesses = false;
            true
        }
        Delivery::Full => true,
        Delivery::Closed => false,
    }
}

/// Tells `subscriber` the Fleet's list changed, if it hasn't heard. Answers
/// whether to keep it.
fn send_fleet(subscriber: &mut Summaries) -> bool {
    if !subscriber.fleet || !subscriber.dirty.is_empty() || subscriber.harnesses {
        return true;
    }
    match subscriber.subscriber.send(Update::FleetChanged) {
        Delivery::Sent => {
            subscriber.fleet = false;
            true
        }
        Delivery::Full => true,
        Delivery::Closed => false,
    }
}

/// Sends `subscriber` the automations of the Projects that changed since it
/// last heard, one update each. Answers whether to keep it.
fn send_automations(subscriber: &mut Summaries) -> bool {
    if subscriber.automations.is_empty()
        || !subscriber.dirty.is_empty()
        || subscriber.harnesses
        || subscriber.fleet
    {
        return true;
    }
    while let Some((project, list)) = subscriber.automations.pop_first() {
        match subscriber
            .subscriber
            .send(Update::Automation(AutomationUpdate::Changed(list.clone())))
        {
            Delivery::Sent => {}
            Delivery::Full => {
                subscriber.automations.insert(project, list);
                return true;
            }
            Delivery::Closed => return false,
        }
    }
    true
}

/// Sends `subscriber` who runs automations, if that changed since it last
/// heard and everything before it went. Answers whether to keep it.
fn send_host(subscriber: &mut Summaries) -> bool {
    if !subscriber.dirty.is_empty()
        || subscriber.harnesses
        || subscriber.fleet
        || !subscriber.automations.is_empty()
    {
        return true;
    }
    let Some(host) = subscriber.host.take() else {
        return true;
    };
    let update = Update::Automation(AutomationUpdate::Host(host.clone()));
    match subscriber.subscriber.send(update) {
        Delivery::Sent => true,
        Delivery::Full => {
            subscriber.host = Some(host);
            true
        }
        Delivery::Closed => false,
    }
}

/// Sends `subscriber` the latest summary of each Session dirty for it, in
/// one update. Answers whether to keep it.
fn send_sessions(subscriber: &mut Summaries, feeds: &HashMap<SessionId, Arc<SessionFeed>>) -> bool {
    if subscriber.sessions.is_empty()
        || !subscriber.dirty.is_empty()
        || subscriber.harnesses
        || subscriber.fleet
        || !subscriber.automations.is_empty()
        || subscriber.host.is_some()
    {
        // Nothing to say, or its queue filled up with the rest.
        return true;
    }
    let sessions = subscriber
        .sessions
        .iter()
        .filter_map(|session| feeds.get(session))
        .map(|feed| feed.read_summary())
        .collect();
    match subscriber
        .subscriber
        .send(Update::SessionsChanged { sessions })
    {
        Delivery::Sent => {
            subscriber.sessions.clear();
            true
        }
        Delivery::Full => true,
        Delivery::Closed => false,
    }
}

/// Sends `follower` its Workspace's detail, or that it was removed.
fn send_detail(follower: &mut Follower, workspaces: &HashMap<WorkspaceId, Facts>) {
    let workspace = follower.workspace;
    let (update, removed) = match workspaces.get(&workspace).and_then(Facts::detail) {
        Some(detail) => (
            Update::Detail {
                detail: Box::new(detail),
            },
            false,
        ),
        None => (Update::WorkspaceRemoved { workspace }, true),
    };
    match follower.subscriber.send(update) {
        Delivery::Sent => {
            follower.dirty = false;
            follower.done = removed;
        }
        Delivery::Full => {}
        Delivery::Closed => follower.done = true,
    }
}

#[cfg(test)]
pub(crate) mod tests;
