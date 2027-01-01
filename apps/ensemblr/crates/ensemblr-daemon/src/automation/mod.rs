//! Project automations (ADR 0250): commands a repository's merged
//! `.ensemblr/settings.toml` declares, which the daemon runs on an interval
//! once the user turns them on, with no app attached.
//!
//! - [`places`]: where the checkout and the run logs are.
//! - [`store`]: what is on, when each last fired, each run's record.
//! - [`checkout`]: the detached worktree every run executes in; its
//!   declarations are read from the settings blob at the revision it is
//!   pinned to, never from its working tree.
//! - [`fetch`]: a fetch under the Project's gate, what it caches and
//!   persists, and the approvals it invalidates.
//! - [`engine`]: the tick that decides what is due, and the run's life.
//! - [`job`]: the run as a job of the compute queue: its environment, its
//!   token and the last approval check.
//! - [`pickup`]: issue pickup, a run that starts a Session for each ready
//!   issue (ADR 0275).
//! - [`ops`]: the socket's requests: list, refresh, enable, disable, run now
//!   and logs. The Control layer has no op for any of them (security rule 1).
//! - [`view`]: what the app and the CLI are shown.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::integrations::LinkTracker;
use ensemblr_core::queue::JobId;
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{AutomationFailure, Failure, PickupRepository};
#[cfg(test)]
use tokio::sync::oneshot;
use tokio::sync::{Mutex as AsyncMutex, Notify, OwnedMutexGuard, Semaphore};
use tokio::task::JoinHandle;

use crate::shared::Shared;
use crate::state::lock;

pub(crate) mod charge;
pub(crate) mod checkout;
pub(crate) mod engine;
pub(crate) mod fetch;
pub(crate) mod job;
pub(crate) mod limit;
pub(crate) mod ops;
mod permit;
pub(crate) mod pickup;
pub(crate) mod places;
pub(crate) mod run;
pub(crate) mod store;
pub(crate) mod view;

#[cfg(test)]
mod tests;

pub(crate) use ops::handle;

/// What the engine's tick reads the time with: milliseconds since the Unix
/// epoch.
type Now = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The time as the daemon reads it. A test replaces it to drive the engine.
struct Clock(Mutex<Now>);

impl fmt::Debug for Clock {
    /// Writes `Clock`: the function inside it has no text form.
    ///
    /// # Errors
    ///
    /// A formatter error when `formatter` can't be written.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Clock")
    }
}

/// The most Base branches the daemon follows at once: after an update every
/// Project may need one.
pub(crate) const FOLLOWS_AT_ONCE: usize = 4;

/// The declaration the checkout held at its last fetch, and how that fetch
/// went.
#[derive(Debug, Clone, Default)]
pub(crate) struct Cached {
    /// The declared automations; `None` while the Project was never read.
    pub(crate) declared: Option<Arc<BTreeMap<AutomationName, Automation>>>,
    /// The whole settings file at the verified revision: what a run's
    /// environment, its Infisical link and the next Base branch read.
    pub(crate) settings: Option<Arc<RepoSettings>>,
    /// The trackers whose list of links in that file can't be read.
    pub(crate) unread_links: Vec<LinkTracker>,
    /// The last fetch's error, when the last fetch failed.
    pub(crate) fetch_error: Option<String>,
    /// The fetched revision that error is of, when it couldn't be kept.
    pub(crate) refused: Option<String>,
}

/// The engine's state, shared through [`Shared`].
#[derive(Debug)]
pub(crate) struct Automations {
    clock: Clock,
    gates: Mutex<BTreeMap<ProjectId, Arc<AsyncMutex<()>>>>,
    cache: Mutex<BTreeMap<ProjectId, Cached>>,
    repositories: Mutex<BTreeMap<ProjectId, PickupRepository>>,
    /// The Projects whose Base branch is waiting to be followed.
    following: Mutex<BTreeSet<ProjectId>>,
    /// A place for each Base branch that is followed at once.
    pub(crate) follows: Semaphore,
    takes_dirty: Mutex<BTreeSet<ProjectId>>,
    takes_refreshing: Mutex<BTreeMap<ProjectId, Arc<Notify>>>,
    takes_candidates: Mutex<Vec<(ProjectId, AutomationName)>>,
    takes_draining: Mutex<BTreeSet<ProjectId>>,
    /// Workspaces logged as holding issues nobody can tell.
    pub(crate) takes_unattributed: Mutex<BTreeSet<WorkspaceId>>,
    pickup_drained: Mutex<BTreeSet<SessionId>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    jobs: Mutex<BTreeMap<AutomationRunId, JobId>>,
    in_flight: Mutex<BTreeSet<ProjectId>>,
    on: AtomicBool,
    wake: Arc<Notify>,
    started: Instant,
    recoveries: Mutex<BTreeMap<ProjectId, Duration>>,
    failed_archives: Mutex<BTreeSet<WorkspaceId>>,
    /// What was logged as keeping a finished pickup's Workspace.
    kept_archives: Mutex<BTreeSet<(WorkspaceId, pickup::Guard)>>,
    #[cfg(test)]
    skew: Mutex<Duration>,
    #[cfg(test)]
    preparation: Mutex<Option<Arc<Notify>>>,
    #[cfg(test)]
    launch: Mutex<Option<Pause>>,
    #[cfg(test)]
    mint: Mutex<Option<oneshot::Sender<String>>>,
}

/// A test's rendezvous with a run: the run notifies `reached`, then waits for
/// `resume`.
#[cfg(test)]
#[derive(Debug, Clone, Default)]
pub(crate) struct Pause {
    /// Notified by the run once it is there.
    pub(crate) reached: Arc<Notify>,
    /// Notified by the test to let the run go on.
    pub(crate) resume: Arc<Notify>,
}

impl Default for Automations {
    /// An engine that reads the wall clock and holds nothing yet.
    ///
    /// # Returns
    ///
    /// The state.
    fn default() -> Self {
        Self {
            clock: Clock(Mutex::new(Arc::new(system_now))),
            gates: Mutex::default(),
            cache: Mutex::default(),
            repositories: Mutex::default(),
            following: Mutex::default(),
            follows: Semaphore::new(FOLLOWS_AT_ONCE),
            takes_dirty: Mutex::default(),
            takes_refreshing: Mutex::default(),
            takes_candidates: Mutex::default(),
            takes_draining: Mutex::default(),
            takes_unattributed: Mutex::default(),
            pickup_drained: Mutex::default(),
            tasks: Mutex::default(),
            jobs: Mutex::default(),
            in_flight: Mutex::default(),
            on: AtomicBool::new(false),
            wake: Arc::default(),
            started: Instant::now(),
            recoveries: Mutex::default(),
            failed_archives: Mutex::default(),
            kept_archives: Mutex::default(),
            #[cfg(test)]
            skew: Mutex::default(),
            #[cfg(test)]
            preparation: Mutex::default(),
            #[cfg(test)]
            launch: Mutex::default(),
            #[cfg(test)]
            mint: Mutex::default(),
        }
    }
}

/// The wall clock, in milliseconds since the Unix epoch.
fn system_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

impl Automations {
    /// The time now, in milliseconds since the Unix epoch.
    pub(crate) fn now(&self) -> i64 {
        let clock = Arc::clone(&lock(&self.clock.0));
        clock()
    }

    /// When the daemon started, by the clock [`Self::now`] reads.
    pub(crate) fn started_at(&self) -> i64 {
        let running = i64::try_from(self.monotonic().as_millis()).unwrap_or(i64::MAX);
        self.now().saturating_sub(running)
    }

    /// Replaces the clock, so a test drives the engine's time.
    pub(crate) fn set_clock(&self, now: impl Fn() -> i64 + Send + Sync + 'static) {
        *lock(&self.clock.0) = Arc::new(now);
    }

    /// How long the daemon has run, on the monotonic clock: the wall clock
    /// moving, back or forward, doesn't move it.
    pub(crate) fn monotonic(&self) -> Duration {
        let elapsed = self.started.elapsed();
        #[cfg(test)]
        let elapsed = elapsed + *lock(&self.skew);
        elapsed
    }

    /// Moves the monotonic clock forward by `by`, so a test waits out a
    /// retry period.
    #[cfg(test)]
    pub(crate) fn advance_monotonic(&self, by: Duration) {
        *lock(&self.skew) += by;
    }

    /// Whether the checkout of `project`, which needs a recovery fetch, may
    /// be fetched again: never tried, or last tried at least `every` ago on
    /// the monotonic clock.
    pub(crate) fn recovery_due(&self, project: ProjectId, every: Duration) -> bool {
        lock(&self.recoveries)
            .get(&project)
            .is_none_or(|last| self.monotonic().saturating_sub(*last) >= every)
    }

    /// Notes that the checkout of `project` is being fetched now, for
    /// [`Self::recovery_due`].
    pub(crate) fn recovery_tried(&self, project: ProjectId) {
        lock(&self.recoveries).insert(project, self.monotonic());
    }

    /// The Project's gate. Whoever fetches its checkout, or records and
    /// submits one of its runs, holds it, so the check that the Project is
    /// idle stays true until the run it allows is recorded.
    pub(crate) fn gate(&self, project: ProjectId) -> Arc<AsyncMutex<()>> {
        Arc::clone(lock(&self.gates).entry(project).or_default())
    }

    /// The declaration cached for `project`, read from the settings its
    /// checkout last verified, which the store keeps, the first time it is
    /// asked for.
    pub(crate) fn cached(&self, shared: &Shared, project: ProjectId) -> Cached {
        if let Some(found) = lock(&self.cache).get(&project) {
            return found.clone();
        }
        let loaded = checkout::load_pinned(shared, project);
        lock(&self.cache).entry(project).or_insert(loaded).clone()
    }

    /// The repository the pickups of `project` read, as it was last worked out.
    pub(crate) fn repository(&self, project: ProjectId) -> Option<PickupRepository> {
        lock(&self.repositories).get(&project).cloned()
    }

    /// Keeps `repository` as the one the pickups of `project` read, and says
    /// whether that is another than before.
    pub(crate) fn put_repository(&self, project: ProjectId, repository: PickupRepository) -> bool {
        let before = lock(&self.repositories).insert(project, repository.clone());
        before != Some(repository)
    }

    /// Caches what the checkout declares after a fetch, and that fetch's
    /// error.
    pub(crate) fn put_cached(&self, project: ProjectId, cached: Cached) {
        lock(&self.cache).insert(project, cached);
    }

    /// Records that the last fetch of `project`'s checkout failed with
    /// `error`, or succeeded when `None`, leaving the declaration as it was.
    /// `refused` is the revision that was fetched and couldn't be kept.
    pub(crate) fn put_fetch_error(
        &self,
        shared: &Shared,
        project: ProjectId,
        error: Option<String>,
        refused: Option<String>,
    ) {
        let current = Cached {
            fetch_error: error,
            refused,
            ..self.cached(shared, project)
        };
        self.put_cached(project, current);
    }

    /// Records that the automatic archive of `workspace` failed once begun, so
    /// this daemon doesn't try it, or the user's archive script, again.
    pub(crate) fn archive_failed(&self, workspace: WorkspaceId) {
        lock(&self.failed_archives).insert(workspace);
    }

    /// Whether an automatic archive of `workspace` failed since the daemon
    /// started.
    pub(crate) fn has_failed_to_archive(&self, workspace: WorkspaceId) -> bool {
        lock(&self.failed_archives).contains(&workspace)
    }

    /// Notes that `guard` keeps `workspace` from its automatic archive, and
    /// answers whether it is the first time since the daemon started.
    fn first_kept(&self, workspace: WorkspaceId, guard: pickup::Guard) -> bool {
        lock(&self.kept_archives).insert((workspace, guard))
    }

    /// Keeps `task` so the daemon's stop ends it.
    pub(crate) fn track(&self, task: JoinHandle<()>) {
        let mut tasks = lock(&self.tasks);
        tasks.retain(|known| !known.is_finished());
        tasks.push(task);
    }

    /// Remembers the compute-queue job of a run until it ends.
    pub(crate) fn put_job(&self, run: AutomationRunId, job: JobId) {
        lock(&self.jobs).insert(run, job);
    }

    /// Forgets the job of `run`, answering it.
    pub(crate) fn take_job(&self, run: AutomationRunId) -> Option<JobId> {
        lock(&self.jobs).remove(&run)
    }

    /// The job of `run`, if the queue holds it still.
    pub(crate) fn job_of(&self, run: AutomationRunId) -> Option<JobId> {
        lock(&self.jobs).get(&run).copied()
    }

    /// Claims the right to tick `project`: `false` while an earlier tick of
    /// it, stuck on a fetch say, is still going.
    pub(crate) fn claim_tick(&self, project: ProjectId) -> bool {
        lock(&self.in_flight).insert(project)
    }

    /// Gives the claim on `project`'s tick back.
    pub(crate) fn release_tick(&self, project: ProjectId) {
        lock(&self.in_flight).remove(&project);
    }

    /// Forgets everything the engine holds in memory about `project`.
    pub(crate) fn forget_project(&self, project: ProjectId) {
        lock(&self.cache).remove(&project);
        lock(&self.takes_dirty).remove(&project);
        lock(&self.repositories).remove(&project);
        lock(&self.gates).remove(&project);
        lock(&self.recoveries).remove(&project);
    }

    /// Makes every run's environment preparation wait until the returned
    /// notification is sent, so a test drives what happens meanwhile.
    ///
    /// # Returns
    ///
    /// The notification that lets one waiting preparation go on.
    #[cfg(test)]
    pub(crate) fn hold_preparation(&self) -> Arc<Notify> {
        let held = Arc::new(Notify::new());
        *lock(&self.preparation) = Some(Arc::clone(&held));
        held
    }

    /// Where a test holds a run's environment preparation; nothing in a
    /// release build.
    #[cfg(test)]
    pub(crate) async fn preparation_point(&self) {
        let held = lock(&self.preparation).clone();
        if let Some(held) = held {
            held.notified().await;
        }
    }

    /// Where a test holds a run's environment preparation; nothing in a
    /// release build.
    #[cfg(not(test))]
    #[expect(clippy::unused_async, reason = "the test build waits here")]
    pub(crate) async fn preparation_point(&self) {}

    /// Makes the next run stop between its process and that process's watcher.
    ///
    /// # Returns
    ///
    /// What says it is there and lets it go on.
    #[cfg(test)]
    pub(crate) fn hold_launch(&self) -> Pause {
        let pause = Pause::default();
        *lock(&self.launch) = Some(pause.clone());
        pause
    }

    /// Where a test holds a run whose process has no watcher yet.
    #[cfg(test)]
    pub(crate) async fn launch_point(&self) {
        let pause = lock(&self.launch).take();
        if let Some(pause) = pause {
            pause.reached.notify_one();
            pause.resume.notified().await;
        }
    }

    /// The next token a run's preparation mints, for a test to check.
    ///
    /// # Returns
    ///
    /// The channel the token's hex arrives on.
    #[cfg(test)]
    pub(crate) fn watch_mint(&self) -> oneshot::Receiver<String> {
        let (sender, receiver) = oneshot::channel();
        *lock(&self.mint) = Some(sender);
        receiver
    }

    /// Hands `token`, a run's, to the test that watches for one.
    #[cfg(test)]
    pub(crate) fn mint_point(&self, token: &str) {
        if let Some(watching) = lock(&self.mint).take() {
            let _listening = watching.send(token.to_owned());
        }
    }

    /// Says the engine has something to look at: an automation was turned
    /// on, or one already is. Takes and returns nothing.
    pub(crate) fn wake_engine(&self) {
        self.on.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }

    /// Says no automation is on, until [`Self::wake_engine`]. The caller
    /// reads the store again after it, so a turn-on that lands meanwhile
    /// isn't lost.
    pub(crate) fn engine_idle(&self) {
        self.on.store(false, Ordering::SeqCst);
    }

    /// The notification the engine parks on, for a loop that holds the
    /// daemon's state only weakly.
    pub(crate) fn wake_handle(&self) -> Arc<Notify> {
        Arc::clone(&self.wake)
    }

    /// Whether an automation may be on.
    pub(crate) fn engine_wanted(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    /// Ends the engine's loop and every run's watcher.
    pub(crate) fn abort_tasks(&self) {
        for task in lock(&self.tasks).drain(..) {
            task.abort();
        }
    }
}

/// Runs as the daemon starts: marks the runs a stopped daemon left queued or
/// running `cancelled` and starts the engine.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
pub(crate) fn started(shared: &Arc<Shared>) {
    engine::start(shared);
}

/// Tears the Project's automation down between the two checks of
/// [`crate::projects::remove`]: the first, made before this, refuses a
/// removal that would end a run for nothing; the second, made after, sees a
/// Workspace created meanwhile and is the only check that can refuse once a
/// run was ended. This takes the Project's gate, which stops every admission,
/// fetch, enable and refresh for it, and ends the run that holds the Project.
/// A queued job settles at once; one that is preparing its environment or
/// waiting for the gate races the cancellation; one with a process is killed
/// by it. It returns only once the job's end is confirmed. The caller keeps
/// the guard until the Project is out of the records, after which a request
/// that waited for the gate finds the Project gone.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project being removed.
///
/// # Returns
///
/// The gate's guard.
///
/// # Errors
///
/// `unknown_project` when the Project was removed while this waited for the
/// gate; `internal` when the store can't say whether a run holds it; and
/// [`AutomationFailure::Busy`] when the run's end isn't confirmed within
/// [`crate::compute_queue::CANCEL_WAIT`], which refuses the removal.
pub(crate) async fn removing(
    shared: &Arc<Shared>,
    project: ProjectId,
) -> Result<OwnedMutexGuard<()>, Failure> {
    removing_within(shared, project, crate::compute_queue::CANCEL_WAIT).await
}

/// [`removing`] with the time the run gets to end spelled out.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project being removed.
/// * `wait` - how long the run's end may take before the removal is refused.
///
/// # Returns
///
/// The gate's guard.
///
/// # Errors
///
/// As [`removing`].
async fn removing_within(
    shared: &Arc<Shared>,
    project: ProjectId,
    wait: Duration,
) -> Result<OwnedMutexGuard<()>, Failure> {
    let guard = shared.automations.gate(project).lock_owned().await;
    if !shared.state.records().projects.contains_key(&project) {
        return Err(Failure::UnknownProject { project });
    }
    let active = store::active(&shared.state.store(), project).map_err(|error| {
        tracing::warn!(%project, %error, "couldn't read whether a run holds a Project being removed");
        Failure::Internal
    })?;
    let Some((running, run)) = active else {
        return Ok(guard);
    };
    let Some(job) = shared.automations.job_of(run) else {
        return Ok(guard);
    };
    if let Err(failure) = crate::compute_queue::cancel(shared, job) {
        tracing::info!(%project, ?failure, "couldn't cancel a removed Project's run");
    }
    let ended = crate::compute_queue::wait(shared, job);
    if tokio::time::timeout(wait, ended).await.is_err() {
        tracing::warn!(%project, "a removed Project's run is still going: the removal is refused");
        return Err(Failure::Automation(AutomationFailure::Busy { running }));
    }
    Ok(guard)
}

/// Runs as a Project is removed, once it is out of the records and with
/// [`removing`]'s guard still held: deletes its automation rows and its
/// `automations/<project id>` folder, forgets its gate and its cache, and
/// prunes the checkout's registration from the Project's clone, which stays
/// on disk. Nothing is pushed: the Project is gone for every subscriber.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project that was removed.
/// * `clone` - where its clone was, if it had a place.
pub(crate) fn project_removed(
    shared: &Arc<Shared>,
    project: ProjectId,
    clone: Option<std::path::PathBuf>,
) {
    if let Err(error) = store::drop_project(&mut shared.state.store(), project) {
        tracing::warn!(%project, %error, "couldn't delete a removed Project's automation rows");
    }
    shared.automations.forget_project(project);
    crate::fleet::runner::ended(shared);
    let folder = places::project_dir(&shared.config.places, project);
    if let Err(error) = std::fs::remove_dir_all(&folder)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%project, path = %folder.display(), %error, "couldn't delete a removed Project's automation folder");
    }
    if let Some(clone) = clone
        && tokio::runtime::Handle::try_current().is_ok()
    {
        let shared = Arc::clone(shared);
        shared
            .tasks
            .clone()
            .spawn(async move { checkout::prune(&shared.config, &clone).await });
    }
}

/// Runs as the daemon stops: ends the engine and the runs' watchers. The
/// queue ends the jobs themselves.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
pub(crate) fn stopping(shared: &Shared) {
    shared.automations.abort_tasks();
}
