//! What clients see change: the hub of subscribers, the one file watcher
//! and the change stats of every live Workspace (ADR 0108). Every live
//! Workspace is watched from the daemon's start, or its creation, until its
//! worktree goes, so the sidebar and the Board show each one's changes as
//! they happen, not only the one on screen. A Workspace opens with its
//! first detail subscriber, which the lifecycle hears of (phase 4,
//! Builder D).
//!
//! Each Workspace the live side is busy with has a worker: one task that
//! takes its jobs in order (open, close, the lifecycle's changes, the
//! watcher's batches), merges what has piled up, and does the blocking
//! part on tokio's blocking pool. One worker per Workspace means its watch
//! and its stats never race. A worker that watches nothing and has nothing
//! to do goes; the next job starts another.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{Failure, RequestId, Response, WatchProblem, WatchState};
use tokio::runtime::Handle;
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::task::spawn_blocking;

use crate::automation::fetch::follow_base;
use crate::config::Config;
use crate::git::WorkspaceGit;
use crate::hub::Hub;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::{Shared, StartError};
use crate::state::lock;
use crate::stats::Stats;
use crate::watch::{Batch, Sink, Watch};
use crate::{review, sessions, settings_ops, terminals, workspaces};

/// How many Workspaces nobody has open may have their changes worked out
/// at once, so the daemon's start, or a commit every Workspace of a
/// Project sees, doesn't take every core.
const CLOSED_AT_ONCE: usize = 2;

/// The live side of the daemon.
#[derive(Debug, Clone)]
pub(crate) struct Live {
    /// Every subscriber, and the latest of what they follow.
    pub(crate) hub: Hub,
    config_changes: watch::Sender<u64>,
    inner: Arc<Inner>,
}

/// What the workers share.
#[derive(Debug)]
struct Inner {
    hub: Hub,
    watch: Watch,
    workers: Mutex<HashMap<WorkspaceId, mpsc::UnboundedSender<Job>>>,
    registrations: Mutex<()>,
    /// The daemon, for the lifecycle's hooks; set by the first subscriber.
    shared: OnceLock<Weak<Shared>>,
    runtime: Handle,
    closed: Semaphore,
}

/// What a worker is asked to do.
#[derive(Debug)]
enum Job {
    /// Its first detail subscriber came.
    Open(WorkspaceGit),
    /// Its last detail subscriber left: it stays watched, and its Changes
    /// panel's sources go.
    Close,
    /// A daemon operation changed what git sees, or removes the worktree.
    Changed(Option<WorkspaceGit>),
    /// The watcher saw something.
    Batch(Batch),
}

impl Live {
    /// Starts routing immediately for an in-process daemon on `config`.
    pub(crate) fn start(config: &Config) -> Result<Self, StartError> {
        let (live, start) = Self::prepare(config)?;
        let _started = start.send(());
        Ok(live)
    }

    /// Prepares the file watcher for `config` inside a tokio runtime.
    /// Returns the live state and a sender that releases its event router.
    /// # Errors
    /// Returns runtime, config-directory or watcher initialization errors.
    pub(crate) fn prepare(
        config: &Config,
    ) -> Result<(Self, std::sync::mpsc::Sender<()>), StartError> {
        let runtime = Handle::try_current().map_err(|error| StartError::Watch(Box::new(error)))?;
        let directory = &config.places.config_dir;
        let config_dir = fs::create_dir_all(directory)
            .and_then(|()| directory.canonicalize())
            .map_err(|source| StartError::Directory {
                path: directory.clone(),
                source,
            })?;
        let config_changes = watch::channel(0).0;
        let (watch, start) =
            Watch::prepare(&config_dir, config_changes.clone(), config.watch_files)
                .map_err(|error| StartError::Watch(Box::new(error)))?;
        let hub = Hub::new();
        Ok((
            Self {
                hub: hub.clone(),
                config_changes,
                inner: Arc::new(Inner {
                    hub,
                    watch,
                    workers: Mutex::default(),
                    registrations: Mutex::default(),
                    shared: OnceLock::new(),
                    runtime,
                    closed: Semaphore::new(CLOSED_AT_ONCE),
                }),
            },
            start,
        ))
    }

    /// The daemon's shared state as an `Arc`, while the daemon lives: what a
    /// call that starts a task or closes a Session from a plain `&Shared`
    /// needs (phase 21's Child worktrees).
    pub(crate) fn owner(&self) -> Option<Arc<Shared>> {
        self.inner.shared()
    }

    /// Stops the watcher.
    pub(crate) fn stop(&self) {
        self.inner.watch.stop();
        lock(&self.inner.workers).clear();
    }

    /// A daemon operation changed what git sees in `workspace`: create,
    /// rename, archive, restore, delete. `None` means its worktree is going
    /// or gone, and the watcher lets go of it; `Some` means it is there:
    /// watch it, and work out its changes again.
    pub(crate) fn worktree_changed(&self, workspace: WorkspaceId, git: Option<&WorkspaceGit>) {
        match git {
            Some(git) => self.inner.send(workspace, Job::Changed(Some(git.clone()))),
            None => self.inner.send_if_busy(workspace, Job::Changed(None)),
        }
    }

    /// Ticks whenever `config.json` may have changed, an editor's
    /// replace-by-rename included.
    pub(crate) fn config_changes(&self) -> watch::Receiver<u64> {
        self.config_changes.subscribe()
    }

    fn attach(&self, shared: &Arc<Shared>) {
        self.inner.shared.get_or_init(|| Arc::downgrade(shared));
    }

    fn unfollowed(&self, workspaces: Vec<WorkspaceId>) {
        for workspace in workspaces {
            self.inner.send_if_busy(workspace, Job::Close);
        }
    }
}

/// The daemon's state is open: every live Workspace whose worktree is
/// there is watched from now on.
pub(crate) fn started(shared: &Arc<Shared>) {
    let live = &shared.live;
    live.attach(shared);
    let ids: Vec<WorkspaceId> = shared.state.records().workspaces.keys().copied().collect();
    for workspace in ids {
        // `git` refuses an archived Workspace and a missing worktree.
        if let Ok(git) = workspaces::git(shared, workspace) {
            live.inner.send(workspace, Job::Changed(Some(git)));
        }
    }
}

/// Opens a summaries subscription → `WorkspacesSubscribed`, Sessions'
/// summaries included.
pub(crate) fn subscribe_workspaces(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let live = &shared.live;
    live.attach(shared);
    let (projects, workspaces, sessions) = live.hub.subscribe_summaries(subscriber);
    Response::WorkspacesSubscribed {
        projects,
        workspaces,
        sessions,
        harnesses: live.hub.harnesses(),
    }
}

/// Opens a detail subscription → `WorkspaceSubscribed`. The first one for
/// `workspace` opens it: the watcher starts, its changes are worked out,
/// and the lifecycle hears of it (`workspaces::opened`).
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`], or what `workspaces::git` refuses.
pub(crate) fn subscribe_workspace(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    let live = &shared.live;
    let _registration = lock(&live.inner.registrations);
    live.attach(shared);
    let git = workspaces::git(shared, workspace)?;
    let (detail, first) = live
        .hub
        .subscribe_detail(workspace, subscriber)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    if first {
        live.inner.send(workspace, Job::Open(git));
    }
    Ok(Response::WorkspaceSubscribed {
        detail: Box::new(detail),
    })
}

/// Ends `subscription` on `connection` of those `shared` holds, a Session
/// subscription's included. Whether there was one.
pub(crate) fn unsubscribe(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let _registration = lock(&shared.live.inner.registrations);
    shared.live.attach(shared);
    let Some(unfollowed) = shared.live.hub.unsubscribe(connection, subscription) else {
        return sessions::unsubscribe(shared, connection, subscription)
            || terminals::unsubscribe(shared, connection, subscription)
            || review::unsubscribe(shared, connection, subscription)
            || settings_ops::unsubscribe(shared, connection, subscription)
            || crate::compute_queue::unsubscribe(shared, connection, subscription)
            || crate::control::unsubscribe(shared, connection, subscription)
            || crate::memory::feed::unsubscribe(shared, connection, subscription)
            || crate::integrations::unsubscribe(shared, connection, subscription);
    };
    shared.live.unfollowed(unfollowed);
    true
}

/// Ends every subscription of `connection`, which has gone, in `shared`.
pub(crate) fn disconnected(shared: &Arc<Shared>, connection: ConnectionId) {
    let _registration = lock(&shared.live.inner.registrations);
    shared.live.attach(shared);
    sessions::disconnected(shared, connection);
    terminals::disconnected(shared, connection);
    review::disconnected(shared, connection);
    settings_ops::disconnected(shared, connection);
    crate::compute_queue::disconnected(shared, connection);
    crate::control::disconnected(shared, connection);
    crate::integrations::disconnected(shared, connection);
    crate::memory::feed::disconnected(shared, connection);
    let unfollowed = shared.live.hub.disconnected(connection);
    shared.live.unfollowed(unfollowed);
}

impl Inner {
    /// Gives `workspace`'s worker `job`, starting one if it has none.
    fn send(self: &Arc<Self>, workspace: WorkspaceId, job: Job) {
        let mut workers = lock(&self.workers);
        let worker = workers.entry(workspace).or_insert_with(|| {
            let (sender, jobs) = mpsc::unbounded_channel();
            let worker = Worker {
                inner: Arc::clone(self),
                workspace,
                myself: sender.downgrade(),
                git: None,
                watched: None,
                stats: None,
            };
            self.runtime.spawn(worker.run(jobs));
            sender
        });
        // Only a stopped daemon's workers are gone.
        let _stopped = worker.send(job);
    }

    /// Gives `workspace`'s worker `job` if it has one: without one, nothing
    /// is watched or worked out for it.
    fn send_if_busy(&self, workspace: WorkspaceId, job: Job) {
        if let Some(worker) = lock(&self.workers).get(&workspace) {
            let _stopped = worker.send(job);
        }
    }

    fn shared(&self) -> Option<Arc<Shared>> {
        self.shared.get().and_then(Weak::upgrade)
    }
}

/// What a worker takes from the jobs that piled up.
#[derive(Debug, Default)]
struct Plan {
    opened: bool,
    recompute: bool,
    batch: Batch,
}

/// One Workspace's worker.
#[derive(Debug)]
struct Worker {
    inner: Arc<Inner>,
    workspace: WorkspaceId,
    /// Its own queue, for the watcher's batches.
    myself: mpsc::WeakUnboundedSender<Job>,
    /// Where its git is, as it was last told; `None` once its worktree goes.
    git: Option<WorkspaceGit>,
    /// What the watcher watches for it.
    watched: Option<WorkspaceGit>,
    /// Its changes, kept while it is watched.
    stats: Option<Stats>,
}

impl Worker {
    async fn run(mut self, mut jobs: mpsc::UnboundedReceiver<Job>) {
        while let Some(job) = jobs.recv().await {
            let mut plan = Plan::default();
            self.take(job, &mut plan);
            while let Ok(job) = jobs.try_recv() {
                self.take(job, &mut plan);
            }
            self.step(plan).await;
            if self.watched.is_none() {
                // Under the lock, so no job can slip in between.
                let mut workers = lock(&self.inner.workers);
                if jobs.is_empty() {
                    workers.remove(&self.workspace);
                    return;
                }
            }
        }
    }

    fn take(&mut self, job: Job, plan: &mut Plan) {
        match job {
            Job::Open(git) => {
                self.git = Some(git);
                plan.opened = true;
            }
            Job::Close => {}
            Job::Changed(git) => {
                plan.recompute |= git.is_some();
                self.git = git;
            }
            Job::Batch(batch) => plan.batch.merge(batch),
        }
    }

    /// Carries out `plan`: opens or closes the watch to match the worker's git
    /// view, works the change stats out again or updates the changed paths,
    /// and tells the parts of the daemon that follow this Workspace. Updates
    /// the worker's watch and stats and returns nothing.
    ///
    /// Phase 10's review reads the plan's batch after the stats took it.
    async fn step(&mut self, plan: Plan) {
        let wanted = self.git.clone();
        let kept = matches!(
            (&self.watched, &wanted),
            (Some(watched), Some(wanted)) if watched.same_watch(wanted)
        );
        if self.watched.is_some() && !kept {
            self.close().await;
        }
        let batch = &plan.batch;
        let mut recompute = plan.recompute || batch.rescan || batch.refs || batch.index;
        if let (Some(git), None) = (wanted, &self.watched) {
            self.open(git).await;
            self.follow_base();
            recompute = true;
        }
        let watched = self.watched.is_some();
        if let Some(reason) = plan.batch.problem.filter(|_| watched) {
            self.inner
                .hub
                .put_watch(self.workspace, WatchState::Degraded { reason });
        }
        if watched && let Some(shared) = self.inner.shared() {
            shared.files.changed(self.workspace, &plan.batch);
        }
        let Some(git) = self.git.clone() else {
            return;
        };
        if recompute || (watched && self.stats.is_none()) {
            self.recompute(git).await;
        } else if watched && !plan.batch.paths.is_empty() {
            self.update(git, plan.batch.paths.clone()).await;
        }
        self.tell(&plan, watched);
    }

    /// Has the Base branch followed as this Workspace starts to be watched: it
    /// may have moved while nothing watched the clone.
    fn follow_base(&self) {
        if let Some(shared) = self.inner.shared() {
            let records = shared.state.records();
            if let Some(entry) = records.workspaces.get(&self.workspace) {
                follow_base(&shared, entry.workspace.project, false);
            }
        }
    }

    /// Tells the daemon's followers of this Workspace what `plan` changed,
    /// once its stats have taken it: the files index, the Workspace's
    /// settings and the review. `watched` says whether the watch is open.
    fn tell(&self, plan: &Plan, watched: bool) {
        let Some(shared) = self.inner.shared() else {
            return;
        };
        if plan.opened && watched {
            crate::files::index::warm(&shared, self.workspace);
            workspaces::opened(&shared, self.workspace);
        }
        if watched && touches_settings(&plan.batch) {
            workspaces::reread_settings(&shared, self.workspace);
        }
        review::worktree_changed(&shared, self.workspace, self.stats.as_ref(), &plan.batch);
    }

    async fn open(&mut self, git: WorkspaceGit) {
        let Some(myself) = self.myself.upgrade() else {
            return;
        };
        let sink: Sink = Box::new(move |batch| {
            // The worker has gone only once its watch has.
            let _gone = myself.send(Job::Batch(batch));
        });
        let inner = Arc::clone(&self.inner);
        let workspace = self.workspace;
        let registered = git.clone();
        let watch =
            match spawn_blocking(move || inner.watch.open(workspace, &registered, sink)).await {
                Ok(Ok(())) => WatchState::Watching,
                Ok(Err(reason)) => WatchState::Degraded { reason },
                Err(error) => {
                    tracing::error!(%error, %workspace, "watching a Workspace panicked");
                    WatchState::Degraded {
                        reason: WatchProblem::Failed,
                    }
                }
            };
        self.watched = Some(git);
        self.inner.hub.put_watch(workspace, watch);
    }

    async fn close(&mut self) {
        let inner = Arc::clone(&self.inner);
        let workspace = self.workspace;
        if let Err(error) = spawn_blocking(move || inner.watch.close(workspace)).await {
            tracing::error!(%error, %workspace, "closing a Workspace's watch panicked");
        }
        self.watched = None;
        self.stats = None;
        if let Some(shared) = self.inner.shared() {
            shared.files.forget(workspace);
        }
        self.inner.hub.put_watch(workspace, WatchState::Closed);
    }

    /// Works out everything again, and keeps it while watched. A Workspace
    /// nobody has open waits for its turn.
    async fn recompute(&mut self, git: WorkspaceGit) {
        let inner = Arc::clone(&self.inner);
        let watched = self.watched.is_some();
        let _turn = if inner.hub.followed(self.workspace) {
            None
        } else {
            inner.closed.acquire().await.ok()
        };
        let workspace = self.workspace;
        let before = self.stats.take();
        match spawn_blocking(move || Stats::compute(&git, before)).await {
            Ok(Ok(stats)) => {
                self.publish(&stats);
                self.stats = watched.then_some(stats);
            }
            Ok(Err(error)) => {
                tracing::warn!(%error, %workspace, "couldn't work out a Workspace's changes");
                self.stats = None;
            }
            Err(error) => {
                tracing::error!(%error, %workspace, "working out a Workspace's changes panicked");
                self.stats = None;
            }
        }
    }

    /// Works out `paths` again.
    async fn update(&mut self, git: WorkspaceGit, paths: BTreeSet<PathBuf>) {
        let Some(mut stats) = self.stats.take() else {
            return self.recompute(git).await;
        };
        let workspace = self.workspace;
        let updated = spawn_blocking(move || {
            let updated = stats.update(&git, &paths);
            (stats, updated)
        })
        .await;
        match updated {
            Ok((stats, Ok(()))) => {
                self.publish(&stats);
                self.stats = Some(stats);
            }
            // Without stats, the next batch works everything out again.
            Ok((_, Err(error))) => {
                tracing::warn!(%error, %workspace, "couldn't work out a Workspace's changes");
            }
            Err(error) => {
                tracing::error!(%error, %workspace, "working out a Workspace's changes panicked");
            }
        }
    }

    fn publish(&self, stats: &Stats) {
        self.inner
            .hub
            .put_changes(self.workspace, stats.totals(), stats.files());
    }
}

/// Whether `batch` may have changed `.ensemblr/settings.toml`.
fn touches_settings(batch: &Batch) -> bool {
    let settings = Path::new(ensemblr_core::settings::FILE);
    batch.rescan
        || batch
            .paths
            .iter()
            .any(|path| path == settings || settings.starts_with(path))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use ensemblr_core::WorkspaceId;
    use ensemblr_core::paths::Places;
    use ensemblr_protocol::{
        ChangeTotals, FileStatus, RequestId, ServerFrame, Update, WatchState, WorkspaceDetail,
    };
    use tokio::sync::mpsc;
    use tokio::time::timeout;

    use super::{Job, Live};
    use crate::config::Config;
    use crate::git::read::tests::git;
    use crate::hub::tests::{detail, subscriber, workspace_id};
    use crate::outbox::ConnectionId;
    use crate::shared::Shared;
    use crate::stats::tests::{Repo, repo};

    /// The budget for an edit to reach a detail subscriber (ADR 0108).
    const WITHIN: Duration = Duration::from_secs(1);
    /// Generous, for what has no budget.
    const EVENTUALLY: Duration = Duration::from_secs(10);

    struct Open {
        live: Live,
        _places: tempfile::TempDir,
        repo: Repo,
        received: mpsc::Receiver<ServerFrame>,
    }

    /// A live side with one Workspace open, its first detail settled.
    async fn open() -> Open {
        let places = tempfile::tempdir().unwrap();
        let live = Live::start(&Config::new(Places::under(places.path()))).unwrap();
        let repo = repo("bach");
        let id = workspace_id(1);
        live.hub.put_workspace(detail(id, "bach"));
        let (subscriber, mut received) = subscriber(1, 1, 64);
        live.hub.subscribe_detail(id, subscriber).unwrap();
        live.inner.send(id, Job::Open(repo.git.clone()));
        next_detail(&mut received, EVENTUALLY, |detail| {
            detail.watch == WatchState::Watching && detail.summary.changes.is_some()
        })
        .await;
        Open {
            live,
            _places: places,
            repo,
            received,
        }
    }

    /// The first detail that `wanted` takes within `within`.
    async fn next_detail(
        received: &mut mpsc::Receiver<ServerFrame>,
        within: Duration,
        wanted: impl Fn(&WorkspaceDetail) -> bool,
    ) -> WorkspaceDetail {
        timeout(within, async {
            loop {
                match received.recv().await {
                    Some(ServerFrame::Update {
                        update: Update::Detail { detail },
                        ..
                    }) if wanted(&detail) => return *detail,
                    Some(_) => {}
                    None => panic!("the hub dropped the subscriber"),
                }
            }
        })
        .await
        .expect("no such detail came")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn editing_a_file_shows_in_the_detail_within_a_second() {
        let mut open = open().await;

        fs::write(open.repo.git.worktree.join("a.txt"), "one\n").unwrap();

        let detail = next_detail(&mut open.received, WITHIN, |detail| {
            !detail.files.is_empty()
        })
        .await;
        assert_eq!(detail.files[0].path, "a.txt");
        assert_eq!(detail.files[0].status, FileStatus::Modified);
        open.live.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_commit_recomputes_and_moves_ahead() {
        let mut open = open().await;

        fs::write(open.repo.git.worktree.join("c.txt"), "c\n").unwrap();
        git(&open.repo.git.worktree, &["add", "c.txt"]);
        git(
            &open.repo.git.worktree,
            &["commit", "--quiet", "--message", "c"],
        );

        let detail = next_detail(&mut open.received, EVENTUALLY, |detail| {
            detail
                .summary
                .changes
                .is_some_and(|changes| changes.ahead == 1)
        })
        .await;
        assert_eq!(detail.files.len(), 1);
        open.live.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_new_tree_of_directories_is_seen() {
        let mut open = open().await;

        fs::create_dir_all(open.repo.git.worktree.join("a/b")).unwrap();
        fs::write(open.repo.git.worktree.join("a/b/f"), "f\n").unwrap();
        next_detail(&mut open.received, EVENTUALLY, |detail| {
            detail.files.iter().any(|file| file.path == "a/b/f")
        })
        .await;

        fs::write(open.repo.git.worktree.join("a/b/g"), "g\n").unwrap();
        next_detail(&mut open.received, EVENTUALLY, |detail| {
            detail.files.iter().any(|file| file.path == "a/b/g")
        })
        .await;
        open.live.stop();
    }

    /// Waits until the hub's changes for `id` are what `wanted` takes.
    async fn changes_within(
        live: &Live,
        id: WorkspaceId,
        within: Duration,
        wanted: impl Fn(&ChangeTotals) -> bool,
    ) {
        timeout(within, async {
            while !live.hub.changes(id).is_some_and(|changes| wanted(&changes)) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the changes didn't come");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_last_follower_leaving_keeps_the_watch_until_the_worktree_goes() {
        let open = open().await;
        let id = workspace_id(1);

        let unfollowed = open.live.hub.disconnected(ConnectionId(1));
        assert_eq!(unfollowed, [id]);
        open.live.unfollowed(unfollowed);
        fs::write(open.repo.git.worktree.join("a.txt"), "one\n").unwrap();
        changes_within(&open.live, id, WITHIN, |changes| changes.files == 1).await;
        assert!(open.live.inner.watch.is_open(id));

        open.live.worktree_changed(id, None);
        timeout(EVENTUALLY, async {
            while super::lock(&open.live.inner.workers).contains_key(&id) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the worker stayed");
        assert!(!open.live.inner.watch.is_open(id));
        open.live.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unsubscribing_and_disconnecting_end_subscriptions() {
        let places = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            harnesses: false,
            ..Config::new(Places::under(places.path()))
        })
        .unwrap();
        let id = workspace_id(1);
        shared.live.hub.put_workspace(detail(id, "bach"));
        let (summaries, _one) = subscriber(1, 1, 8);
        let (follower, _two) = subscriber(1, 2, 8);
        shared.live.hub.subscribe_summaries(summaries);
        shared.live.hub.subscribe_detail(id, follower).unwrap();

        assert!(super::unsubscribe(&shared, ConnectionId(1), RequestId(1)));
        assert!(!super::unsubscribe(&shared, ConnectionId(1), RequestId(1)));
        assert!(shared.live.hub.followed(id));
        super::disconnected(&shared, ConnectionId(1));
        assert!(!shared.live.hub.followed(id));
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_workspace_nobody_has_open_shows_an_edit_within_a_second() {
        let places = tempfile::tempdir().unwrap();
        let live = Live::start(&Config::new(Places::under(places.path()))).unwrap();
        let repo = repo("bach");
        let id = workspace_id(1);
        live.hub.put_workspace(detail(id, "bach"));

        live.worktree_changed(id, Some(&repo.git));
        changes_within(&live, id, EVENTUALLY, |changes| changes.files == 0).await;
        fs::write(repo.git.worktree.join("a.txt"), "one\n").unwrap();

        changes_within(&live, id, WITHIN, |changes| changes.files == 1).await;
        assert!(!live.hub.followed(id));
        live.worktree_changed(id, None);
        live.stop();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn config_json_changes_tick() {
        let places = tempfile::tempdir().unwrap();
        let config = Config::new(Places::under(places.path()));
        let live = Live::start(&config).unwrap();
        let mut ticks = live.config_changes();

        let staged = config.places.config_dir.join("config.json.tmp");
        fs::write(&staged, "{}").unwrap();
        fs::rename(&staged, config.places.config_file()).unwrap();

        timeout(EVENTUALLY, ticks.changed()).await.unwrap().unwrap();
        live.stop();
    }
}
