//! The update worker and install boundary shared by both daemons.

mod checking;
mod exec;
mod launch;
mod self_check;
mod startup;

use std::collections::HashSet;
use std::future::Future;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_base::build::UpdatePolicy;
use ensemblr_base::update::{UpdateBlocked, UpdateRestart, UpdateSnapshot, UpdateState};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::{App, Blocked};

pub use launch::Relaunch;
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
    admitted: Condvar,
    changed: Notify,
    operation: Arc<tokio::sync::Mutex<()>>,
    swap: watch::Sender<Swap>,
    cancel: watch::Sender<bool>,
    desktops: AtomicUsize,
}

/// One local desktop connection present until its daemon socket closes.
#[derive(Debug)]
#[must_use]
pub struct DesktopConnection(Arc<Updates>);

impl Drop for DesktopConnection {
    /// Removes this desktop from the update worker's connected count.
    fn drop(&mut self) {
        self.0.desktops.fetch_sub(1, Ordering::Relaxed);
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
    installed: Option<crate::install::Installed>,
    prompts: usize,
}

/// Keeps an admitted prompt ahead of a requested swap until recording finishes.
#[derive(Debug)]
#[must_use]
pub struct PromptAdmission(Arc<Updates>);

impl PromptAdmission {
    /// Runs `start` for this admitted prompt even while an install is waiting.
    pub fn before_turn(&self, start: impl FnOnce()) -> bool {
        let gate = self.0.gate();
        if gate.stopped {
            return false;
        }
        start();
        true
    }
}

impl Drop for PromptAdmission {
    /// Releases the prompt's reservation and wakes a waiting installer.
    fn drop(&mut self) {
        self.0.gate().prompts -= 1;
        self.0.admitted.notify_all();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Swap {
    Idle,
    Committing,
    Committed,
    NotDurable,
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
        Arc::new(Self {
            installation,
            preference: None,
            state: watch::channel(UpdateSnapshot {
                policy,
                automatic_updates: enabled,
                last_install_error: None,
                state,
            })
            .0,
            gate: Mutex::default(),
            admitted: Condvar::new(),
            changed: Notify::new(),
            operation: Arc::default(),
            swap: watch::channel(Swap::Idle).0,
            cancel: watch::channel(false).0,
            desktops: AtomicUsize::default(),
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

    /// Registers a local desktop connection for the lifetime of the returned guard.
    pub fn desktop_connected(self: &Arc<Self>) -> DesktopConnection {
        self.desktops.fetch_add(1, Ordering::Relaxed);
        DesktopConnection(Arc::clone(self))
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
        self.admitted.notify_all();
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
                snapshot.state = UpdateState::Idle;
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
            self.set_state(state);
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
            }
        }))
    }

    /// Invalidates pending work so the blocking download can end during daemon shutdown.
    pub fn stop(&self) {
        self.gate().stopped = true;
        self.admitted.notify_all();
        self.cancel.send_replace(true);
    }

    /// Whether the install's local admission wait should end without a swap.
    pub fn cancelled_admission(&self) -> bool {
        *self.cancel.borrow() || !self.state.borrow().automatic_updates
    }

    /// Records a turn starting under the same gate that checks for idle work before a swap.
    pub fn before_turn(&self, start: impl FnOnce()) -> bool {
        let gate = self.gate();
        if gate.stopped || self.snapshot().state == UpdateState::Installing {
            return false;
        }
        start();
        true
    }

    /// Admits a prompt before any queue mutation until the caller records it.
    pub fn admit_prompt(self: &Arc<Self>) -> Option<PromptAdmission> {
        let mut gate = self.gate();
        if gate.stopped || self.snapshot().state == UpdateState::Installing {
            return None;
        }
        gate.prompts += 1;
        Some(PromptAdmission(Arc::clone(self)))
    }

    /// Waits for an install to commit so the daemon can start shutting down.
    pub async fn restart_due(&self) {
        let mut swaps = self.swap.subscribe();
        let _ready = swaps
            .wait_for(|swap| matches!(swap, Swap::Committed | Swap::NotDurable))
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
            Swap::NotDurable => Some(installation.stop_after_failed_sync()),
            _ => None,
        }
    }
}

impl Updates {
    /// Marks the swap past its cancellation point only while the preference still permits it.
    fn permit_swap(&self, generation: u64) -> bool {
        if !self.preference_allows_swap() {
            return false;
        }
        let gate = self.gate();
        if gate.stopped || gate.generation != generation {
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
    pub async fn install<G: FnOnce(bool) + Send + 'static>(
        self: &Arc<Self>,
        version: String,
        defer: bool,
        reopen: bool,
        admit: impl FnOnce() -> Result<G, UpdateRestart> + Send + 'static,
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
            updates.install_held(version, defer, reopen, admit, || runtime.block_on(hint))
        })
        .await
        {
            Ok(result) => result,
            Err(error) => UpdateRestart::Failed {
                reason: error.to_string(),
            },
        }
    }

    /// Reserves local turn admission before sending a restart hint or doing file I/O.
    fn reserve<G>(
        &self,
        version: &str,
        defer: bool,
        admit: impl FnOnce() -> Result<G, UpdateRestart>,
    ) -> Result<(u64, Option<G>), UpdateRestart> {
        let gate = self.gate();
        let snapshot = self.snapshot();
        if gate.stopped || !snapshot.automatic_updates || snapshot.state == UpdateState::Installing
        {
            return Err(UpdateRestart::Unavailable);
        }
        if snapshot.state
            != (UpdateState::Ready {
                version: version.to_owned(),
            })
        {
            return Err(UpdateRestart::Stale);
        }
        let generation = gate.generation;
        if defer {
            return Ok((generation, None));
        }
        self.state.send_modify(|snapshot| {
            snapshot.state = UpdateState::Installing;
            snapshot.last_install_error = None;
        });
        let (gate, _) = self
            .admitted
            .wait_timeout_while(gate, ADMISSION_LIMIT, |gate| {
                gate.prompts != 0 && !gate.stopped && gate.generation == generation
            })
            .unwrap_or_else(PoisonError::into_inner);
        let waiting = if gate.stopped || gate.generation != generation {
            Err(UpdateRestart::Unavailable)
        } else if gate.prompts != 0 {
            Err(UpdateRestart::Failed {
                reason: "A prompt did not finish recording before the update deadline.".into(),
            })
        } else {
            Ok(())
        };
        drop(gate);
        let admission = waiting.and_then(|()| admit());
        let gate = self.gate();
        let admission = if gate.stopped || gate.generation != generation {
            Err(UpdateRestart::Unavailable)
        } else {
            admission
        };
        if admission.is_err() && !gate.stopped {
            self.state.send_modify(|snapshot| {
                snapshot.state = if snapshot.automatic_updates {
                    UpdateState::Ready {
                        version: version.to_owned(),
                    }
                } else {
                    UpdateState::Idle
                }
            });
        }
        admission.map(|admission| (generation, Some(admission)))
    }

    /// Saves the deferral or swaps the staged candidate under an exclusive operation lane.
    fn install_held<G: FnOnce(bool)>(
        &self,
        version: String,
        defer: bool,
        reopen: bool,
        admit: impl FnOnce() -> Result<G, UpdateRestart>,
        hint: impl FnOnce(),
    ) -> UpdateRestart {
        let Some(installation) = self.installation.as_ref() else {
            return UpdateRestart::Unavailable;
        };
        let reopen = self.should_reopen(reopen);
        let (generation, admission) = match self.reserve(&version, defer, admit) {
            Ok(reservation) => reservation,
            Err(result) => return result,
        };
        let installed = installation.updater().and_then(|updater| {
            if !defer
                && let Some(installed) = installation.pending_forward(&updater)?
                && installed.marker.version == version
            {
                hint();
                return installation
                    .finish_install(&updater, &installed, || self.permit_swap(generation));
            }
            let staged = updater
                .staged()?
                .filter(|staged| staged.version == version)
                .ok_or(crate::UpdateError::NothingStaged)?;
            if self.enabled_generation() != Some(generation) {
                return Err(crate::UpdateError::Cancelled);
            }
            if defer {
                updater.defer_install(&staged)
            } else {
                hint();
                if self.enabled_generation() != Some(generation) {
                    return Err(crate::UpdateError::Cancelled);
                }
                installation
                    .install(&updater, &staged, reopen, || self.permit_swap(generation))
                    .map(|installed| self.gate().installed = Some(installed))
            }
        });
        if let Some(finish) = admission {
            finish(installed.is_ok());
        }
        match installed {
            Ok(()) => {
                if !defer {
                    self.swap.send_replace(Swap::Committed);
                }
                UpdateRestart::Accepted
            }
            Err(error) => {
                if *self.swap.borrow() == Swap::Committing {
                    self.swap.send_replace(
                        if matches!(
                            error,
                            crate::UpdateError::Swap(crate::swap::SwapError::Durability { .. })
                        ) {
                            Swap::NotDurable
                        } else {
                            Swap::Idle
                        },
                    );
                }
                let reason = install_failure_reason(installation, &version, &error);
                self.install_failed(installation, generation, version, &error);
                UpdateRestart::Failed { reason }
            }
        }
    }

    /// Resolves an explicit reopen request or a connected desktop for a peer install.
    fn should_reopen(&self, explicit: bool) -> bool {
        explicit || self.desktops.load(Ordering::Relaxed) != 0
    }

    /// Publishes a retryable Ready state only when the same staged artifact still verifies.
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
            && !matches!(
                error,
                crate::UpdateError::SelfCheck(_)
                    | crate::UpdateError::InstalledSelfCheck(_)
                    | crate::UpdateError::RunningCopyChanged
                    | crate::UpdateError::NotNewer { .. }
            )
            && self.enabled_generation() == Some(generation)
            && installation
                .updater()
                .and_then(|updater| updater.verified_staged(&version))
                .unwrap_or(false);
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
    }
}

/// Adds the manual install link when the installed copy cannot self-check.
fn install_failure_reason(
    installation: &launch::Installation,
    version: &str,
    error: &crate::UpdateError,
) -> String {
    if matches!(error, crate::UpdateError::InstalledSelfCheck(_)) {
        return format!(
            "The installed daemon could not report its version. Download the update at {}",
            installation.release_url(version)
        );
    }
    install_error_text(error)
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
