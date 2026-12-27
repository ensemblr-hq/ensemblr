//! The update worker and install boundary shared by both daemons.

mod admission;
mod checking;
mod exec;
mod launch;
mod self_check;
mod startup;

pub use crate::marker::DesktopProcess;

use std::cell::Cell;
use std::collections::HashSet;
use std::future::Future;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_base::build::UpdatePolicy;
use ensemblr_base::update::{UpdateBlocked, UpdateRestart, UpdateSnapshot, UpdateState};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::{App, Blocked};

pub use admission::Admitted;
#[cfg(target_os = "linux")]
pub use launch::appimage_path;
pub use launch::{Relaunch, relaunch_update};
pub use self_check::{StoreFormats, self_check_entry, self_check_json};

const CHECK_INTERVAL: Duration = Duration::from_hours(4);
const ADMISSION_LIMIT: Duration = Duration::from_secs(10);
const WATCH_TIMEOUT: Duration = Duration::from_secs(1);
const INSTALL_ERROR: &str = "The application update failed. See the daemon log for details.";

/// The saved update switch and the reader for the app that owns it.
type Preference = (std::path::PathBuf, fn(&Path) -> bool);

/// One daemon's update state. The worker and install requests share one operation lane.
#[derive(Debug)]
pub struct Updates {
    installation: Option<launch::Installation>,
    preference: Option<Preference>,
    state: watch::Sender<UpdateSnapshot>,
    gate: Mutex<Gate>,
    drained: Condvar,
    admission_limit: Duration,
    changed: Notify,
    /// How many checks the worker has begun. The worker runs one at a
    /// time, so the check after the one under way is the next to begin.
    begun: AtomicU64,
    /// How many checks the worker has finished, and the snapshot the last
    /// one left, so a check the user asked for can wait for the one it woke
    /// and answer with that check's own result.
    checks: watch::Sender<(u64, UpdateSnapshot)>,
    operation: Arc<tokio::sync::Mutex<()>>,
    swap: watch::Sender<Swap>,
    cancel: watch::Sender<bool>,
}

/// One local desktop connection present until its daemon socket closes.
#[derive(Debug)]
#[must_use]
pub struct DesktopConnection(Arc<Updates>);

impl Drop for DesktopConnection {
    /// Removes this desktop from the update worker's connected count.
    fn drop(&mut self) {
        self.0.gate().desktops -= 1;
    }
}

#[derive(Debug, Default)]
struct Gate {
    generation: u64,
    stopped: bool,
    available: Option<String>,
    seen: HashSet<String>,
    restart_hints: HashSet<String>,
    probation: Option<startup::Probation>,
    rollback_failure: Option<(String, UpdateState)>,
    installed: Option<crate::install::Installed>,
    admitted: usize,
    desktops: usize,
}

impl Gate {
    /// Returns the visible check `state` while a rollback error is unresolved.
    /// Ready and Blocked offers take precedence so the user can act on them.
    /// Download and install progress still report work in progress.
    fn check_state(&self, state: UpdateState) -> UpdateState {
        if let Some((_, failure)) = &self.rollback_failure
            && matches!(
                state,
                UpdateState::Idle
                    | UpdateState::Checking
                    | UpdateState::Failed { .. }
                    | UpdateState::RolledBack { .. }
            )
        {
            return failure.clone();
        }
        state
    }
}

/// What requested this install, including the user's limit on interrupted work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallAction {
    /// Installs now if the current work fits the user's approval.
    Restart {
        approved: u32,
        desktop: Option<DesktopProcess>,
    },
    /// Installs only while idle and without a desktop, otherwise defers.
    Hint,
    /// Records the install for the next startup.
    Defer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Swap {
    Idle,
    Committing,
    Committed,
    /// The exchange happened, but couldn't be synced or verified.
    Unsettled,
}

impl Updates {
    /// Discovers this build's installation and returns a worker with the initial preference.
    #[must_use]
    pub fn new(app: App, version: &str, enabled: bool) -> Arc<Self> {
        Self::with_policy(app, version, enabled, UpdatePolicy::built())
    }

    /// Discovers the installation and binds it to the daemon's data, socket and store formats.
    /// Reads the authoritative preference at the swap boundary; later edits take effect next time.
    #[must_use]
    pub fn new_for_instance(
        app: App,
        version: &str,
        enabled: bool,
        data: &Path,
        socket: &Path,
        preference: Preference,
    ) -> Arc<Self> {
        let policy = UpdatePolicy::built();
        let installation = (policy == UpdatePolicy::SelfUpdating)
            .then(|| launch::Installation::discover(app, version))
            .flatten()
            .map(|installation| installation.with_instance(data, socket));
        let mut updates = Self::with_installation(installation, enabled, policy);
        if let Some(worker) = Arc::get_mut(&mut updates) {
            worker.preference = Some(preference);
        }
        updates
    }

    /// Constructs the worker under the supplied build policy.
    fn with_policy(app: App, version: &str, enabled: bool, policy: UpdatePolicy) -> Arc<Self> {
        let installation = (policy == UpdatePolicy::SelfUpdating)
            .then(|| launch::Installation::discover(app, version))
            .flatten();
        Self::with_installation(installation, enabled, policy)
    }

    /// Initializes watch state for a discovered installation and build policy.
    fn with_installation(
        installation: Option<launch::Installation>,
        enabled: bool,
        policy: UpdatePolicy,
    ) -> Arc<Self> {
        let state = if installation.is_some() {
            UpdateState::Idle
        } else {
            UpdateState::Unsupported
        };
        let snapshot = UpdateSnapshot {
            policy,
            automatic_updates: enabled,
            last_install_error: None,
            state,
        };
        Arc::new(Self {
            installation,
            preference: None,
            state: watch::channel(snapshot.clone()).0,
            gate: Mutex::default(),
            drained: Condvar::new(),
            admission_limit: ADMISSION_LIMIT,
            changed: Notify::new(),
            begun: AtomicU64::new(0),
            checks: watch::channel((0, snapshot)).0,
            operation: Arc::default(),
            swap: watch::channel(Swap::Idle).0,
            cancel: watch::channel(false).0,
        })
    }

    /// Returns the lock that orders preference changes against swaps and status publication.
    fn gate(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the latest public snapshot.
    #[must_use]
    pub fn snapshot(&self) -> UpdateSnapshot {
        self.state.borrow().clone()
    }

    /// Simulates admission closing or reopening in daemon tests.
    #[cfg(any(feature = "test-support", test))]
    pub fn set_installing_for_test(&self, installing: bool) {
        self.set_state_for_test(if installing {
            UpdateState::Installing
        } else {
            UpdateState::Idle
        });
    }

    /// Simulates a worker state change in daemon fixtures.
    #[cfg(any(feature = "test-support", test))]
    pub fn set_state_for_test(&self, state: UpdateState) {
        let _gate = self.gate();
        self.set_state(state);
    }

    /// Subscribes to status changes, including admission reopening after a failed swap.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<UpdateSnapshot> {
        self.state.subscribe()
    }

    /// Registers `app`'s local desktop named by `client` until its connection ends.
    pub fn register_client(
        self: &Arc<Self>,
        app: App,
        client: &str,
        local: bool,
    ) -> Option<DesktopConnection> {
        let prefix = match app {
            App::Ensemblr => "ensemblr-app ",
            App::Concierge => "concierge-app ",
        };
        (local && client.starts_with(prefix)).then(|| {
            self.gate().desktops += 1;
            DesktopConnection(Arc::clone(self))
        })
    }

    /// Returns the snapshot once it differs from `after`, or after a short idle wait.
    pub async fn watch(&self, after: Option<&UpdateSnapshot>) -> UpdateSnapshot {
        let mut changes = self.state.subscribe();
        if let Some(after) = after {
            let _elapsed = tokio::time::timeout(
                WATCH_TIMEOUT,
                changes.wait_for(|snapshot| snapshot != after),
            )
            .await;
        }
        self.snapshot()
    }

    /// Applies the saved preference and invalidates all callbacks from the old generation.
    pub fn set_enabled(&self, enabled: bool) {
        let mut gate = self.gate();
        if gate.stopped || self.snapshot().automatic_updates == enabled {
            return;
        }
        gate.generation = gate.generation.wrapping_add(1);
        self.drained.notify_all();
        self.state.send_modify(|snapshot| {
            snapshot.automatic_updates = enabled;
            if self.installation.is_some()
                && !matches!(
                    snapshot.state,
                    UpdateState::Installing
                        | UpdateState::Blocked {
                            reason: UpdateBlocked::NotWritable,
                            ..
                        }
                )
            {
                snapshot.state = gate.check_state(UpdateState::Idle);
                snapshot.last_install_error = None;
            }
        });
        self.changed.notify_one();
    }

    /// Wakes the check worker for a newly observed peer hint.
    pub fn check_soon(&self) {
        self.changed.notify_one();
    }

    /// Returns the generation of enabled work that can still publish or install.
    fn enabled_generation(&self) -> Option<u64> {
        let gate = self.gate();
        (!gate.stopped && self.snapshot().automatic_updates).then_some(gate.generation)
    }

    /// Sets the public state while holding the caller's operation gate.
    fn set_state(&self, state: UpdateState) {
        self.state.send_if_modified(|snapshot| {
            if snapshot.state == state {
                return false;
            }
            snapshot.last_install_error = None;
            snapshot.state = state;
            true
        });
    }

    /// Updates the state only if `generation` is current; returns whether work may continue.
    fn publish(&self, generation: u64, state: UpdateState) -> bool {
        let gate = self.gate();
        let active =
            !gate.stopped && gate.generation == generation && self.snapshot().automatic_updates;
        if active {
            self.set_state(gate.check_state(state));
        }
        active
    }

    /// Returns the latest version this worker observed in its own feed.
    #[must_use]
    pub fn available_hint(&self) -> Option<String> {
        self.gate().available.clone()
    }

    /// Schedules an ordinary check once for an otherwise unseen version.
    pub fn receive_available_hint(&self, version: String) {
        let mut gate = self.gate();
        if !gate.stopped && self.snapshot().automatic_updates && gate.seen.insert(version) {
            self.check_soon();
        }
    }

    /// Claims a restart hint once and returns it only when the same release is ready locally.
    #[must_use]
    pub fn receive_restart_hint(&self, version: String) -> Option<String> {
        let mut gate = self.gate();
        let snapshot = self.snapshot();
        let fresh = gate.restart_hints.insert(version.clone());
        (fresh
            && !gate.stopped
            && snapshot.automatic_updates
            && snapshot.state
                == (UpdateState::Ready {
                    version: version.clone(),
                }))
        .then_some(version)
    }

    /// Starts the single update worker if this installation can update itself.
    #[must_use]
    pub fn spawn(self: &Arc<Self>, mut stopping: watch::Receiver<bool>) -> Option<JoinHandle<()>> {
        self.installation.as_ref()?;
        let updates = Arc::clone(self);
        Some(tokio::spawn(async move {
            let mut timer = tokio::time::interval(CHECK_INTERVAL);
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut etag = None;
            loop {
                tokio::select! {
                    biased;
                    _ = stopping.changed() => break,
                    () = updates.changed.notified() => etag = None,
                    _ = timer.tick() => {}
                }
                let Some(generation) = updates.enabled_generation() else {
                    continue;
                };
                let lane = tokio::select! {
                    biased;
                    _ = stopping.changed() => break,
                    lane = Arc::clone(&updates.operation).lock_owned() => lane,
                };
                updates.begun.fetch_add(1, Ordering::SeqCst);
                let worker = Arc::clone(&updates);
                let check = tokio::task::spawn_blocking(move || {
                    let _lane = lane;
                    worker.check(generation, etag)
                });
                etag = tokio::select! {
                    biased;
                    _ = stopping.changed() => break,
                    result = check => result.unwrap_or_else(|error| {
                        tracing::warn!(%error, "the update worker failed");
                        None
                    }),
                };
                updates.checks.send_modify(|(count, left)| {
                    *count = count.wrapping_add(1);
                    *left = updates.snapshot();
                });
            }
        }))
    }

    /// Invalidates pending work so the blocking download can end during daemon shutdown.
    pub fn stop(&self) {
        self.close(&mut self.gate());
    }

    /// Waits for an install to commit so the daemon can start shutting down.
    pub async fn restart_due(&self) {
        let mut swaps = self.swap.subscribe();
        let _ready = swaps
            .wait_for(|swap| matches!(swap, Swap::Committed | Swap::Unsettled))
            .await;
    }

    /// Cancels uncommitted work. A swap already past its cancellation point finishes the handoff.
    pub async fn stop_and_relaunch(&self) -> Option<Relaunch> {
        self.stop();
        let mut swaps = self.swap.subscribe();
        let swap = *swaps
            .wait_for(|swap| *swap != Swap::Committing)
            .await
            .ok()?;
        let installation = self.installation.as_ref()?;
        match swap {
            Swap::Committed => Some(installation.relaunch(self.gate().installed.take())),
            Swap::Unsettled => Some(installation.stop_unsettled()),
            _ => None,
        }
    }
}

impl Updates {
    /// Marks `action` past cancellation under the same gate that registers desktops.
    /// A desktop joining after this check can meet the next daemon and see the version notice.
    /// The hint never asks that desktop to quit, so its draft stays in the app.
    fn permit_swap(
        &self,
        generation: u64,
        action: InstallAction,
        desktop_deferred: &Cell<bool>,
    ) -> bool {
        if !self.preference_allows_swap() {
            return false;
        }
        let gate = self.gate();
        if gate.stopped || gate.generation != generation {
            return false;
        }
        if action == InstallAction::Hint && gate.desktops != 0 {
            desktop_deferred.set(true);
            return false;
        }
        self.swap.send_replace(Swap::Committing);
        true
    }

    /// Reads the saved switch immediately before a swap; a later change applies next time.
    fn preference_allows_swap(&self) -> bool {
        self.preference
            .as_ref()
            .is_none_or(|(path, read)| read(path))
    }

    /// Serializes an install or deferral. An admitted restart sends its hint before the swap.
    pub async fn install(
        self: &Arc<Self>,
        version: String,
        action: InstallAction,
        busy: impl FnOnce() -> usize + Send + 'static,
        hint: impl Future<Output = ()> + Send + 'static,
    ) -> UpdateRestart {
        if self
            .installation
            .as_ref()
            .is_none_or(launch::Installation::extracted)
            || self.enabled_generation().is_none()
        {
            return UpdateRestart::Unavailable;
        }
        let mut cancelled = self.cancel.subscribe();
        let lane = tokio::select! {
            biased;
            _ = cancelled.wait_for(|stopped| *stopped) => return UpdateRestart::Unavailable,
            lane = Arc::clone(&self.operation).lock_owned() => lane,
        };
        let updates = Arc::clone(self);
        let runtime = tokio::runtime::Handle::current();
        match tokio::task::spawn_blocking(move || {
            let _lane = lane;
            updates.install_held(version, action, busy, || runtime.block_on(hint))
        })
        .await
        {
            Ok(result) => result,
            Err(error) => UpdateRestart::Failed {
                reason: error.to_string(),
            },
        }
    }

    /// Installs or defers `version` for `action` under the operation lock.
    /// Uses `busy` to count interrupted work and `hint` to signal the accepted action.
    /// Returns the restart outcome.
    fn install_held(
        &self,
        version: String,
        action: InstallAction,
        busy: impl FnOnce() -> usize,
        hint: impl FnOnce(),
    ) -> UpdateRestart {
        let Some(installation) = self.installation.as_ref() else {
            return UpdateRestart::Unavailable;
        };
        let (generation, live) = match self.reserve(&version, action, busy) {
            Ok(reservation) => reservation,
            Err(result) => return result,
        };
        let installed =
            self.apply_install(installation, &version, (generation, action), live, hint);
        self.settle_swap(&installed);
        match installed {
            Ok(deferred) => {
                if deferred && live {
                    let gate = self.gate();
                    if !gate.stopped {
                        self.restore_ready(&version);
                    }
                }
                UpdateRestart::Accepted
            }
            Err(error) => {
                let reason = install_failure_reason(installation, &version, &error);
                self.install_failed(installation, generation, version, &error);
                UpdateRestart::Failed { reason }
            }
        }
    }

    /// Settles `installed`, stopping admission permanently before publishing an exchanged copy.
    fn settle_swap(&self, installed: &Result<bool, crate::UpdateError>) {
        let state = if matches!(installed, Ok(false)) {
            Swap::Committed
        } else if *self.swap.borrow() == Swap::Committing
            && installed
                .as_ref()
                .is_err_and(crate::UpdateError::after_exchange)
        {
            Swap::Unsettled
        } else {
            Swap::Idle
        };
        if matches!(state, Swap::Committed | Swap::Unsettled) {
            self.stop();
        }
        self.swap.send_replace(state);
    }

    /// Applies `version` for the reserved request. Returns true if deferred.
    fn apply_install(
        &self,
        installation: &launch::Installation,
        version: &str,
        (generation, action): (u64, InstallAction),
        live: bool,
        hint: impl FnOnce(),
    ) -> Result<bool, crate::UpdateError> {
        let updater = installation.updater()?;
        if self.enabled_generation() != Some(generation) {
            return Err(crate::UpdateError::Cancelled);
        }
        let reopen = match action {
            InstallAction::Restart { desktop, .. } => crate::marker::Reopen {
                requested: true,
                desktop,
            },
            _ => false.into(),
        };
        if let Some(installed) = installation.pending_forward(&updater)?
            && installed.marker.version == version
        {
            if !live {
                return Ok(true);
            }
            hint();
            return self
                .commit_or_defer(
                    generation,
                    action,
                    |permit| {
                        installation.finish_install(&updater, &installed, Some(reopen), permit)
                    },
                    || Ok(()),
                )
                .map(|result| result.is_none());
        }
        let staged = updater
            .staged()?
            .filter(|staged| staged.version == version)
            .ok_or(crate::UpdateError::NothingStaged)?;
        if self.enabled_generation() != Some(generation) {
            return Err(crate::UpdateError::Cancelled);
        }
        let defer = || updater.defer_install(&staged);
        if !live {
            defer()?;
            return Ok(true);
        }
        hint();
        if self.enabled_generation() != Some(generation) {
            return Err(crate::UpdateError::Cancelled);
        }
        if let Some(installed) = self.commit_or_defer(
            generation,
            action,
            |permit| installation.install(&updater, &staged, reopen, permit),
            defer,
        )? {
            self.gate().installed = Some(installed);
            Ok(false)
        } else {
            Ok(true)
        }
    }

    /// Runs `commit` with the last swap check and calls `defer` if a desktop joined.
    fn commit_or_defer<T>(
        &self,
        generation: u64,
        action: InstallAction,
        commit: impl FnOnce(&dyn Fn() -> bool) -> Result<T, crate::UpdateError>,
        defer: impl FnOnce() -> Result<(), crate::UpdateError>,
    ) -> Result<Option<T>, crate::UpdateError> {
        let desktop_deferred = Cell::new(false);
        let result = commit(&|| self.permit_swap(generation, action, &desktop_deferred));
        if desktop_deferred.get() && self.enabled_generation() == Some(generation) {
            defer()?;
            Ok(None)
        } else {
            result.map(Some)
        }
    }

    /// Publishes the failure of `version` for `installation` and the active `generation`.
    /// Rechecks the staged copy before offering a retry after `error`.
    /// Wakes the check worker once a retired forward install can be downloaded again.
    fn install_failed(
        &self,
        installation: &launch::Installation,
        generation: u64,
        version: String,
        error: &crate::UpdateError,
    ) {
        tracing::warn!(%error, "application update failed");
        let blocked = match error {
            crate::UpdateError::SwapUnsupported => Some(UpdateBlocked::SwapUnsupported),
            crate::UpdateError::Blocked(blocked) => Some(blocked_reason(blocked)),
            _ => None,
        };
        let retryable = blocked.is_none()
            && install_error_allows_retry(error)
            && self.enabled_generation() == Some(generation)
            && staged_retryable(installation, &version);
        let gate = self.gate();
        if gate.stopped {
            return;
        }
        self.state.send_modify(|snapshot| {
            snapshot.last_install_error = retryable.then(|| INSTALL_ERROR.into());
            snapshot.state = if !snapshot.automatic_updates {
                UpdateState::Idle
            } else if retryable {
                UpdateState::Ready { version }
            } else if let Some(blocked) = blocked {
                installation.blocked(blocked, version)
            } else {
                UpdateState::Failed {
                    reason: install_failure_reason(installation, &version, error),
                }
            };
        });
        drop(gate);
        if matches!(error, crate::UpdateError::ForwardRetired) {
            self.check_soon();
        }
    }
}

/// Whether the install error leaves another attempt on this version possible.
fn install_error_allows_retry(error: &crate::UpdateError) -> bool {
    use crate::UpdateError;
    match error {
        UpdateError::SelfCheck(error) | UpdateError::InstalledSelfCheck(error) => {
            crate::inspect::check_setup_failed(error)
        }
        UpdateError::RunningCopyChanged
        | UpdateError::NotNewer { .. }
        | UpdateError::ForwardRetired => false,
        _ => true,
    }
}

/// Checks whether `version` can still be offered for `installation`.
/// A local read failure leaves the offer pending until the next attempt can verify the copy.
fn staged_retryable(installation: &launch::Installation, version: &str) -> bool {
    let result = installation.updater().and_then(|updater| {
        if let Some(installed) = installation.pending_forward(&updater)? {
            Ok(installed.marker.version == version)
        } else {
            updater.verified_staged(version)
        }
    });
    result.unwrap_or_else(|error| retryable_stage_error(&error))
}

/// Returns whether `error` is inconclusive enough to keep an existing update offer.
fn retryable_stage_error(error: &crate::UpdateError) -> bool {
    #[cfg(target_os = "macos")]
    if let crate::UpdateError::Mac(error @ crate::mac::MacError::Rejected(_)) = error {
        return !error.rejects_candidate();
    }
    checking::io_cause(error).is_some_and(|error| {
        error.kind() != std::io::ErrorKind::NotFound && !staging_refusal(error)
    })
}

/// Adds the manual install link when the installed copy cannot self-check.
fn install_failure_reason(
    installation: &launch::Installation,
    version: &str,
    error: &crate::UpdateError,
) -> String {
    if matches!(error, crate::UpdateError::InstalledSelfCheck(error)
        if !crate::inspect::check_setup_failed(error))
    {
        return format!(
            "The installed daemon could not report its version. Download the update at {}",
            installation.release_url(version)
        );
    }
    install_error_text(error)
}

/// Whether staging rejected access or trust, rather than hitting a local I/O failure.
fn staging_refusal(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{InvalidData, NotADirectory, PermissionDenied, ReadOnlyFilesystem};
    matches!(
        error.kind(),
        InvalidData | NotADirectory | PermissionDenied | ReadOnlyFilesystem
    ) || error.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error())
}

/// Converts a preflight error to the UI's path-free reason.
const fn blocked_reason(blocked: &Blocked) -> UpdateBlocked {
    match blocked {
        Blocked::Translocated(_) => UpdateBlocked::Translocated,
        Blocked::NotWritable(_) => UpdateBlocked::NotWritable,
        Blocked::OtherVolume { .. } => UpdateBlocked::OtherVolume,
    }
}

/// Gives a path-free install error the client can act on.
fn install_error_text(error: &crate::UpdateError) -> String {
    match error {
        crate::UpdateError::SelfCheck(error) | crate::UpdateError::InstalledSelfCheck(error)
            if crate::inspect::check_setup_failed(error) =>
        {
            INSTALL_ERROR.into()
        }
        crate::UpdateError::RunningCopyChanged
        | crate::UpdateError::SelfCheck(_)
        | crate::UpdateError::InstalledSelfCheck(_) => error.to_string(),
        crate::UpdateError::NotNewer { current, .. } => {
            format!("Version {current} is already installed. Restart the app to use it.")
        }
        _ => INSTALL_ERROR.into(),
    }
}

/// Logs the underlying failure and returns a path-free update state.
fn failed(error: &crate::UpdateError) -> UpdateState {
    tracing::warn!(%error, "application update failed");
    UpdateState::Failed {
        reason: install_error_text(error),
    }
}

#[cfg(test)]
mod tests;
