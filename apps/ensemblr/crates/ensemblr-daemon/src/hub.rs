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
//! summaries and kept with its facts like its changes, and the Harnesses'
//! readiness, which summaries subscribers get as `HarnessesChanged`. A
//! change of nothing but a last line, usage or cost reaches summaries
//! subscribers at most four times a second (phase 7, Builder C of phase 6).
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the lifecycle and the server reach these once they merge"
    )
)]

pub(crate) mod sessions;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_core::activity::Activity;
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{
    ChangeTotals, FileChange, HarnessInfo, ProjectInfo, RequestId, SessionSummary, Update,
    WatchState, WorkspaceDetail, WorkspaceSummary,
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

/// Subscribers and what they follow. Cheap to clone: clones share it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Hub {
    state: Arc<Mutex<State>>,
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
    /// A flush is on its way.
    scheduled: bool,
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
}

impl Facts {
    fn summary(&self) -> Option<WorkspaceSummary> {
        let mut summary = self.lifecycle.as_ref()?.summary.clone();
        summary.changes = self.changes;
        Some(summary)
    }

    fn detail(&self) -> Option<WorkspaceDetail> {
        let mut detail = self.lifecycle.clone()?;
        detail.summary.changes = self.changes;
        detail.files.clone_from(&self.files);
        detail.watch = self.watch;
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

    fn session_dirty(&mut self, session: SessionId) {
        for subscriber in &mut self.summaries {
            subscriber.sessions.insert(session);
        }
    }

    fn backlog(&self) -> bool {
        self.summaries
            .iter()
            .any(|subscriber| !subscriber.dirty.is_empty() || !subscriber.sessions.is_empty())
            || self
                .followers
                .iter()
                .any(|follower| follower.dirty && !follower.done)
    }
}

impl Hub {
    /// No subscribers, nothing known.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The lifecycle's view of a Workspace, after any change to its record,
    /// state, setup or settings. The hub keeps the `summary.changes`,
    /// `files` and `watch` it was given by [`Hub::put_changes`] and
    /// [`Hub::put_watch`], whatever `detail` says.
    pub(crate) fn put_workspace(&self, mut detail: WorkspaceDetail) {
        detail.summary.changes = None;
        detail.files = Vec::new();
        detail.watch = WatchState::Closed;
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

    /// A Workspace was deleted.
    pub(crate) fn remove_workspace(&self, workspace: WorkspaceId) {
        self.change(|state| {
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

    /// A Workspace's agents, folded from its Sessions' summaries, for
    /// answers the lifecycle builds. Idle until a Session of it changes.
    ///
    /// Phase 6 step 0 answers idle; Builder C folds the Sessions
    /// (`ensemblr_core::activity::fold`), keeps it with the Workspace's
    /// facts, and sends summaries subscribers the summary when it changes.
    #[expect(
        clippy::unused_self,
        reason = "phase 6 step 0: Builder C reads the facts"
    )]
    pub(crate) fn activity(&self, workspace: WorkspaceId) -> Activity {
        let _ = workspace;
        Activity::default()
    }

    /// Every Harness, as the daemon last probed it.
    pub(crate) fn harnesses(&self) -> Vec<HarnessInfo> {
        self.lock().harnesses.clone()
    }

    /// The Harnesses after a probe.
    ///
    /// Phase 6 step 0 keeps them for new summaries subscribers; Builder C
    /// sends every summaries subscriber `HarnessesChanged` when they
    /// differ.
    pub(crate) fn put_harnesses(&self, harnesses: Vec<HarnessInfo>) {
        self.lock().harnesses = harnesses;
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
            state.session_dirty(session);
        });
    }

    /// A Session's summary changed; its feed tells the hub once until the
    /// hub reads it again.
    pub(crate) fn session_changed(&self, session: SessionId) {
        self.change(|state| state.session_dirty(session));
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

    /// Sends every subscriber what is dirty for it, as it is now.
    pub(crate) fn flush(&self) {
        let mut guard = self.lock();
        let state = &mut *guard;
        state.scheduled = false;
        state.last_flush = Some(Instant::now());
        let projects = &state.projects;
        let workspaces = &state.workspaces;
        let sessions = &state.sessions;
        state.summaries.retain_mut(|subscriber| {
            send_summaries(subscriber, projects, workspaces) && send_sessions(subscriber, sessions)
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

    /// Plans a flush, a frame after the last, if anyone has something
    /// waiting. Outside a runtime there are no clients, and tests flush by
    /// hand.
    fn schedule(&self, state: &mut State) {
        if state.scheduled || !state.backlog() {
            return;
        }
        let Ok(runtime) = Handle::try_current() else {
            return;
        };
        state.scheduled = true;
        let at = state
            .last_flush
            .map_or_else(Instant::now, |last| last + FRAME);
        let hub = self.clone();
        runtime.spawn(async move {
            tokio::time::sleep_until(at).await;
            hub.flush();
        });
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
            Key::Workspace(workspace) => workspaces
                .get(&workspace)
                .and_then(Facts::summary)
                .map_or(Update::WorkspaceRemoved { workspace }, |summary| {
                    Update::WorkspaceChanged { summary }
                }),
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

/// Sends `subscriber` the latest summary of each Session dirty for it, in
/// one update. Answers whether to keep it.
fn send_sessions(subscriber: &mut Summaries, feeds: &HashMap<SessionId, Arc<SessionFeed>>) -> bool {
    if subscriber.sessions.is_empty() || !subscriber.dirty.is_empty() {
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
pub(crate) mod tests {
    use std::path::PathBuf;

    use ensemblr_core::settings::RepoSettings;
    use ensemblr_core::{
        BoardColumn, BranchName, Lifecycle, NameState, Ownership, ProjectId, Source, WorkspaceId,
        WorkspaceName,
    };
    use ensemblr_protocol::{
        ChangeTotals, FileChange, FileStatus, RequestId, ServerFrame, SetupState, Update,
        WatchState, WorkState, WorkspaceDetail, WorkspaceSummary,
    };
    use tokio::sync::mpsc;

    use super::Hub;
    use crate::outbox::{ConnectionId, Outbox, Subscriber};

    pub(crate) fn workspace_id(n: u8) -> WorkspaceId {
        format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
            .parse()
            .unwrap()
    }

    fn project_id() -> ProjectId {
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e00".parse().unwrap()
    }

    /// A live Workspace as the lifecycle would put it.
    pub(crate) fn detail(id: WorkspaceId, name: &str) -> WorkspaceDetail {
        WorkspaceDetail {
            summary: WorkspaceSummary {
                id,
                project: project_id(),
                name: WorkspaceName::new(name).unwrap(),
                naming: NameState::default(),
                branch: BranchName::new(name).unwrap(),
                ownership: Ownership::Cut,
                base: None,
                column: BoardColumn::InProgress,
                rank: String::new(),
                pinned: false,
                lifecycle: Lifecycle::Live,
                state: WorkState::Ready,
                setup: SetupState::NotConfigured,
                changes: None,
                permission_mode: ensemblr_core::PermissionMode::WorkspaceTrusted,
                activity: ensemblr_core::activity::Activity::default(),
            },
            path: PathBuf::from("/nowhere").join(name),
            port: 41_000,
            source: Source::DefaultBranch,
            setup_log: PathBuf::from("/nowhere/setup.log"),
            settings: RepoSettings::default(),
            settings_diagnostics: Vec::new(),
            files: Vec::new(),
            watch: WatchState::Closed,
        }
    }

    /// A subscriber whose connection queues `room` frames.
    pub(crate) fn subscriber(
        connection: u64,
        subscription: u64,
        room: usize,
    ) -> (Subscriber, mpsc::Receiver<ServerFrame>) {
        let (frames, received) = mpsc::channel(room);
        let outbox = Outbox::new(ConnectionId(connection), frames);
        (Subscriber::new(RequestId(subscription), outbox), received)
    }

    fn updates(received: &mut mpsc::Receiver<ServerFrame>) -> Vec<Update> {
        std::iter::from_fn(|| received.try_recv().ok())
            .map(|frame| match frame {
                ServerFrame::Update { update, .. } => update,
                ServerFrame::Response { .. } => panic!("a response from the hub"),
            })
            .collect()
    }

    fn totals(added: u64) -> ChangeTotals {
        ChangeTotals {
            files: 1,
            added,
            ..ChangeTotals::default()
        }
    }

    fn file(added: u64) -> FileChange {
        FileChange {
            path: "a.txt".to_owned(),
            status: FileStatus::Modified,
            lines: Some(ensemblr_protocol::LineCounts { added, removed: 0 }),
        }
    }

    #[test]
    fn many_changes_between_flushes_make_one_update() {
        let hub = Hub::new();
        let id = workspace_id(1);
        hub.put_workspace(detail(id, "bach"));
        let (subscriber, mut received) = subscriber(1, 1, 16);
        let (_, workspaces, _) = hub.subscribe_summaries(subscriber);
        assert_eq!(workspaces.len(), 1);

        for added in 1..=50 {
            hub.put_changes(id, totals(added), vec![file(added)]);
        }
        hub.flush();

        let updates = updates(&mut received);
        assert_eq!(updates.len(), 1);
        let Update::WorkspaceChanged { summary } = &updates[0] else {
            panic!("{updates:?}");
        };
        assert_eq!(summary.changes, Some(totals(50)));
        hub.flush();
        assert!(updates_are_empty(&mut received));
    }

    fn updates_are_empty(received: &mut mpsc::Receiver<ServerFrame>) -> bool {
        updates(received).is_empty()
    }

    #[test]
    fn a_full_queue_keeps_the_latest_until_there_is_room() {
        let hub = Hub::new();
        let id = workspace_id(1);
        hub.put_workspace(detail(id, "bach"));
        let (subscriber, mut received) = subscriber(1, 1, 1);
        hub.subscribe_detail(id, subscriber).unwrap();

        hub.put_changes(id, totals(1), vec![file(1)]);
        hub.flush();
        hub.put_changes(id, totals(2), vec![file(2)]);
        hub.flush();
        hub.put_changes(id, totals(3), vec![file(3)]);
        hub.flush();

        let first = updates(&mut received);
        assert!(
            matches!(&first[..], [Update::Detail { detail }] if detail.summary.changes == Some(totals(1)))
        );
        hub.flush();
        let latest = updates(&mut received);
        assert!(
            matches!(&latest[..], [Update::Detail { detail }] if detail.files == [file(3)]),
            "{latest:?}"
        );
    }

    #[test]
    fn a_subscriber_whose_client_has_gone_is_dropped() {
        let hub = Hub::new();
        let (subscriber, received) = subscriber(1, 1, 4);
        hub.subscribe_summaries(subscriber);
        drop(received);

        hub.put_workspace(detail(workspace_id(1), "bach"));
        hub.flush();

        assert!(hub.lock().summaries.is_empty());
        assert_eq!(hub.unsubscribe(ConnectionId(1), RequestId(1)), None);
    }

    #[test]
    fn a_follower_gets_details_and_finally_the_removal() {
        let hub = Hub::new();
        let id = workspace_id(1);
        hub.put_workspace(detail(id, "bach"));
        let (subscriber, mut received) = subscriber(1, 7, 8);
        let (_, first) = hub.subscribe_detail(id, subscriber).unwrap();
        assert!(first);

        hub.put_watch(id, WatchState::Watching);
        hub.flush();
        hub.remove_workspace(id);
        hub.flush();
        hub.put_workspace(detail(id, "bach"));
        hub.flush();

        let updates = updates(&mut received);
        assert!(
            matches!(
                &updates[..],
                [Update::Detail { detail }, Update::WorkspaceRemoved { workspace }]
                    if detail.watch == WatchState::Watching && *workspace == id
            ),
            "{updates:?}"
        );
        assert_eq!(hub.disconnected(ConnectionId(1)), [id]);
        assert!(!hub.followed(id));
    }

    #[test]
    fn the_lifecycle_cannot_overwrite_what_the_stats_found() {
        let hub = Hub::new();
        let id = workspace_id(1);
        hub.put_changes(id, totals(3), vec![file(3)]);
        hub.put_watch(id, WatchState::Watching);
        let mut stale = detail(id, "bach");
        stale.summary.changes = Some(totals(9));
        hub.put_workspace(stale);

        assert_eq!(hub.changes(id), Some(totals(3)));
        assert_eq!(hub.summaries()[0].changes, Some(totals(3)));
        let (subscriber, _received) = subscriber(1, 1, 1);
        let (detail, _) = hub.subscribe_detail(id, subscriber).unwrap();
        assert_eq!(
            (detail.files, detail.watch),
            (vec![file(3)], WatchState::Watching)
        );
    }

    #[test]
    fn projects_come_before_their_workspaces_and_unsubscribing_names_the_unfollowed() {
        let hub = Hub::new();
        let (summaries, mut received) = subscriber(1, 1, 8);
        hub.subscribe_summaries(summaries);
        let id = workspace_id(1);
        hub.put_workspace(detail(id, "bach"));
        hub.put_project(ensemblr_protocol::ProjectInfo {
            id: project_id(),
            name: ensemblr_core::ProjectName::new("concierge").unwrap(),
            remote: None,
            path: PathBuf::from("/nowhere"),
            cloned: false,
        });
        hub.flush();
        let added = updates(&mut received);
        assert!(
            matches!(
                &added[..],
                [
                    Update::ProjectChanged { .. },
                    Update::WorkspaceChanged { .. }
                ]
            ),
            "{added:?}"
        );

        hub.remove_project(project_id());
        hub.flush();
        let removed = updates(&mut received);
        assert!(
            matches!(&removed[..], [Update::ProjectRemoved { .. }]),
            "{removed:?}"
        );

        let (one, _first) = subscriber(2, 1, 1);
        let (two, _second) = subscriber(2, 2, 1);
        hub.subscribe_detail(id, one).unwrap();
        assert!(!hub.subscribe_detail(id, two).unwrap().1);
        assert_eq!(hub.unsubscribe(ConnectionId(2), RequestId(1)), Some(vec![]));
        assert_eq!(
            hub.unsubscribe(ConnectionId(2), RequestId(2)),
            Some(vec![id])
        );
        assert_eq!(hub.unsubscribe(ConnectionId(2), RequestId(2)), None);
    }

    #[test]
    fn the_hub_keeps_the_harnesses_it_was_given() {
        let hub = Hub::new();
        let codex = ensemblr_protocol::HarnessInfo {
            harness: ensemblr_core::HarnessId::Codex,
            readiness: ensemblr_protocol::Readiness::NotSignedIn,
            program: None,
            can_branch: true,
        };

        hub.put_harnesses(vec![codex.clone()]);

        assert_eq!(hub.harnesses(), [codex]);
    }
}
