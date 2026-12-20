//! Project automations (ADR 0250): commands a repository's merged
//! `.ensemblr/settings.toml` declares, which the daemon runs on an interval
//! once the user turns them on, with no app attached.
//!
//! - [`places`]: where the checkout and the run logs are.
//! - [`store`]: what is on, when each last fired, each run's record.
//! - [`checkout`]: the detached worktree every run executes in and the
//!   declaration is read from.
//! - [`engine`]: the tick that decides what is due, and the run's life.
//! - [`ops`]: the socket's requests: list, refresh, enable, disable, run now
//!   and logs. The Control layer has no op for any of them (security rule 1).
//! - [`view`]: what the app and the CLI are shown.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex};

use ensemblr_core::queue::JobId;
use ensemblr_core::{AutomationRunId, ProjectId};
use ensemblr_core::automation::declaration::Automation;
use ensemblr_core::AutomationName;
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::JoinHandle;

use crate::shared::Shared;
use crate::state::lock;

pub(crate) mod checkout;
pub(crate) mod engine;
pub(crate) mod ops;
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
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Clock")
    }
}

/// The declaration the checkout held at its last fetch, and how that fetch
/// went.
#[derive(Debug, Clone, Default)]
pub(crate) struct Cached {
    /// The declared automations; `None` while the Project has no checkout.
    pub(crate) declared: Option<Arc<BTreeMap<AutomationName, Automation>>>,
    /// The last fetch's error, when the last fetch failed.
    pub(crate) fetch_error: Option<String>,
}

/// The engine's state, shared through [`Shared`].
#[derive(Debug)]
pub(crate) struct Automations {
    clock: Clock,
    gates: Mutex<BTreeMap<ProjectId, Arc<AsyncMutex<()>>>>,
    cache: Mutex<BTreeMap<ProjectId, Cached>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    jobs: Mutex<BTreeMap<AutomationRunId, JobId>>,
    in_flight: Mutex<BTreeSet<ProjectId>>,
}

impl Default for Automations {
    fn default() -> Self {
        Self {
            clock: Clock(Mutex::new(Arc::new(system_now))),
            gates: Mutex::default(),
            cache: Mutex::default(),
            tasks: Mutex::default(),
            jobs: Mutex::default(),
            in_flight: Mutex::default(),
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

    /// Replaces the clock, so a test drives the engine's time.
    pub(crate) fn set_clock(&self, now: impl Fn() -> i64 + Send + Sync + 'static) {
        *lock(&self.clock.0) = Arc::new(now);
    }

    /// The Project's gate. Whoever fetches its checkout, or records and
    /// submits one of its runs, holds it, so the check that the Project is
    /// idle stays true until the run it allows is recorded.
    pub(crate) fn gate(&self, project: ProjectId) -> Arc<AsyncMutex<()>> {
        Arc::clone(lock(&self.gates).entry(project).or_default())
    }

    /// The declaration cached for `project`, read from its checkout the
    /// first time it is asked for.
    pub(crate) fn cached(&self, shared: &Shared, project: ProjectId) -> Cached {
        if let Some(found) = lock(&self.cache).get(&project) {
            return found.clone();
        }
        let loaded = Cached {
            declared: checkout::declared(shared, project).map(Arc::new),
            fetch_error: None,
        };
        lock(&self.cache)
            .entry(project)
            .or_insert(loaded)
            .clone()
    }

    /// Caches what the checkout declares after a fetch, and that fetch's
    /// error.
    pub(crate) fn put_cached(&self, project: ProjectId, cached: Cached) {
        lock(&self.cache).insert(project, cached);
    }

    /// Records that the last fetch of `project`'s checkout failed with
    /// `error`, or succeeded when `None`, leaving the declaration as it was.
    pub(crate) fn put_fetch_error(&self, shared: &Shared, project: ProjectId, error: Option<String>) {
        let mut current = self.cached(shared, project);
        current.fetch_error = error;
        self.put_cached(project, current);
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
        lock(&self.gates).remove(&project);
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

/// Runs as a Project is removed: cancels the run that holds it, deletes its
/// automation rows and its `automations/<project id>` folder, and prunes the
/// checkout's registration from the Project's clone, which stays on disk.
/// Nothing is pushed: the Project is gone for every subscriber.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project being removed.
/// * `clone` - where its clone is, if it has a place.
pub(crate) fn project_removed(
    shared: &Arc<Shared>,
    project: ProjectId,
    clone: Option<std::path::PathBuf>,
) {
    cancel_active(shared, project);
    if let Err(error) = store::drop_project(&mut shared.state.store(), project) {
        tracing::warn!(%project, %error, "couldn't delete a removed Project's automation rows");
    }
    shared.automations.forget_project(project);
    let folder = places::project_dir(&shared.config.places, project);
    if let Err(error) = std::fs::remove_dir_all(&folder)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%project, path = %folder.display(), %error, "couldn't delete a removed Project's automation folder");
    }
    if let (Some(clone), Ok(runtime)) = (clone, tokio::runtime::Handle::try_current()) {
        let shared = Arc::clone(shared);
        runtime.spawn(async move { checkout::prune(&shared.config, &clone).await });
    }
}

/// Cancels the job of the run that holds `project`, if one does.
fn cancel_active(shared: &Arc<Shared>, project: ProjectId) {
    let active = store::active(&shared.state.store(), project).ok().flatten();
    let job = active.and_then(|(_, run)| shared.automations.job_of(run));
    if let Some(job) = job
        && let Err(failure) = crate::compute_queue::cancel(shared, job)
    {
        tracing::info!(%project, ?failure, "couldn't cancel a removed Project's run");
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
