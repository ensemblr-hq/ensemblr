//! The update worker and install boundary shared by both daemons.

mod instance;
mod launch;

use std::collections::HashSet;
use std::future::Future;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_base::build::UpdatePolicy;
use ensemblr_base::update::{
    UpdateBlocked, UpdateProgress, UpdateRestart, UpdateSnapshot, UpdateState,
};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::{App, Blocked, CheckOutcome, Outcome, Recovery, Staged, Step, Updater};

pub use instance::record_instance;
pub use launch::{Relaunch, watchdog_entry};

const CHECK_INTERVAL: Duration = Duration::from_hours(4);
const WATCH_TIMEOUT: Duration = Duration::from_secs(1);
const INSTALL_ERROR: &str = "The application update failed. See the daemon log for details.";

/// One daemon's update state. The worker and install requests share one operation lane.
#[derive(Debug)]
pub struct Updates {
    installation: Option<launch::Installation>,
    state: watch::Sender<UpdateSnapshot>,
    gate: Mutex<Gate>,
    changed: Notify,
    operation: Arc<tokio::sync::Mutex<()>>,
    swap: watch::Sender<Swap>,
    cancel: watch::Sender<bool>,
}

#[derive(Debug, Default)]
struct Gate {
    generation: u64,
    stopped: bool,
    available: Option<String>,
    seen: HashSet<String>,
    restart_hints: HashSet<String>,
    reopen_after_migration: bool,
    pending_confirmation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Swap {
    Idle,
    Committing,
    Committed,
}

impl Updates {
    /// Discovers this build's installation and returns a worker with the initial preference.
    #[must_use]
    pub fn new(app: App, version: &str, enabled: bool) -> Arc<Self> {
        Self::with_policy(app, version, enabled, UpdatePolicy::built())
    }

    /// Discovers this installation and records the instance socket to supervise handoff.
    #[must_use]
    pub fn new_for_socket(app: App, version: &str, enabled: bool, socket: &Path) -> Arc<Self> {
        let policy = UpdatePolicy::built();
        let installation = (policy == UpdatePolicy::SelfUpdating)
            .then(|| launch::Installation::discover(app, version))
            .flatten()
            .map(|installation| installation.with_socket(socket.to_owned()));
        Self::with_installation(installation, enabled, policy)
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
            state: watch::channel(UpdateSnapshot {
                policy,
                automatic_updates: enabled,
                last_install_error: None,
                state,
            })
            .0,
            gate: Mutex::default(),
            changed: Notify::new(),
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

    /// Simulates admission closing or reopening in daemon tests without running a watchdog.
    #[cfg(feature = "test-support")]
    pub fn set_installing_for_test(&self, installing: bool) {
        let _gate = self.gate();
        self.set_state(if installing {
            UpdateState::Installing
        } else {
            UpdateState::Idle
        });
    }

    /// Subscribes to status changes, including admission reopening after a failed swap.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<UpdateSnapshot> {
        self.state.subscribe()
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
        self.state.send_modify(|snapshot| {
            snapshot.automatic_updates = enabled;
            if self.installation.is_some() && snapshot.state != UpdateState::Installing {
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

    /// Recovers interrupted swaps and applies deferred updates before the daemon serves clients.
    /// Checks `permit_swap` just before a deferred swap, so shutdown can cancel it.
    /// A returned relaunch must happen after releasing the instance lock.
    ///
    /// # Errors
    ///
    /// Recovery could not establish which copy is installed.
    pub fn prepare_start(
        &self,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<Option<Relaunch>, crate::UpdateError> {
        let Some(installation) = &self.installation else {
            return Ok(None);
        };
        if installation.extracted() || !installation.config.staging_dir.try_exists()? {
            return Ok(None);
        }
        self.prepare(installation, |updater, staged| {
            installation.install(updater, staged, permit_swap).map(drop)
        })
    }

    /// Settles a prior swap, then installs any applicable deferred update under the current preference.
    fn prepare(
        &self,
        installation: &launch::Installation,
        install: impl FnOnce(&Updater, &Staged) -> Result<(), crate::UpdateError>,
    ) -> Result<Option<Relaunch>, crate::UpdateError> {
        let updater = installation.updater()?;
        if let Some(candidate) = updater.startup_candidate()? {
            if candidate != installation.config.current_version {
                return Ok(Some(installation.relaunch()));
            }
            self.gate().pending_confirmation = true;
            return Ok(None);
        }
        if matches!(
            updater.recover_for_daemon()?,
            Recovery::Settled(Outcome::RolledBack { .. })
        ) {
            return Ok(Some(installation.relaunch()));
        }
        if self.snapshot().automatic_updates
            && let Some(staged) = updater.deferred_install()?
        {
            match install(&updater, &staged) {
                Ok(()) => return Ok(Some(installation.relaunch())),
                Err(error) => {
                    self.set_state(failed(&error));
                    if updater.other_candidate_installed()? {
                        return Ok(Some(installation.relaunch()));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Confirms an installed candidate before a store upgrades, preserving the right to open the UI.
    ///
    /// An update that fails its database migration after confirmation cannot roll itself back.
    ///
    /// # Errors
    ///
    /// The candidate's confirmation could not be made durable.
    pub fn confirm_before_migration(&self) -> Result<(), crate::UpdateError> {
        if self.confirm_candidate()? {
            self.gate().reopen_after_migration = true;
        }
        Ok(())
    }

    /// Confirms this daemon's own candidate before admitting work and reopens its application.
    ///
    /// # Errors
    ///
    /// The candidate's confirmation could not be made durable.
    pub fn confirm_started(&self) -> Result<(), crate::UpdateError> {
        let confirmed = self.confirm_candidate()?;
        let reopen = std::mem::take(&mut self.gate().reopen_after_migration);
        if let Some(installation) = &self.installation
            && (confirmed || reopen)
        {
            installation.open_app();
        }
        Ok(())
    }

    /// Confirms the current installation's candidate, returning whether it owned the marker.
    fn confirm_candidate(&self) -> Result<bool, crate::UpdateError> {
        let Some(installation) = &self.installation else {
            return Ok(false);
        };
        if installation.extracted() {
            return Ok(false);
        }
        let pending = self.gate().pending_confirmation;
        if !pending && !installation.config.staging_dir.try_exists()? {
            return Ok(false);
        }
        let confirmed = installation.updater()?.confirm_started()?;
        if pending && !confirmed {
            return Err(crate::UpdateError::InstallSuperseded);
        }
        if confirmed {
            self.gate().pending_confirmation = false;
        }
        Ok(confirmed)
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
        self.cancel.send_replace(true);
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

    /// Waits for an install to commit so the daemon can start shutting down.
    pub async fn restart_due(&self) {
        let mut swaps = self.swap.subscribe();
        let _ready = swaps.wait_for(|swap| *swap == Swap::Committed).await;
    }

    /// Cancels uncommitted work. A swap already past its cancellation point finishes the handoff.
    pub async fn stop_and_relaunch(&self) -> Option<Relaunch> {
        self.stop();
        let mut swaps = self.swap.subscribe();
        let committed = *swaps
            .wait_for(|swap| *swap != Swap::Committing)
            .await
            .ok()?
            == Swap::Committed;
        committed.then(|| self.relaunch())
    }

    /// Constructs the launch command from this daemon's installation.
    fn relaunch(&self) -> Relaunch {
        self.installation
            .as_ref()
            .map(launch::Installation::relaunch)
            .unwrap_or_default()
    }

    /// Marks the swap past its cancellation point only while the preference still permits it.
    fn permit_swap(&self, generation: u64) -> bool {
        let gate = self.gate();
        if gate.stopped || gate.generation != generation {
            return false;
        }
        self.swap.send_replace(Swap::Committing);
        true
    }

    /// Checks and stages one update, retaining the `ETag` only after a complete check.
    fn check(&self, generation: u64, etag: Option<String>) -> Option<String> {
        let installation = self.installation.as_ref()?;
        let mut previous = self.snapshot().state;
        if previous == UpdateState::Installing || self.enabled_generation() != Some(generation) {
            return etag;
        }
        let result = installation.updater().and_then(|updater| {
            if !installation.extracted()
                && let Some(staged) = updater.deferred_install()?
                && updater.verified_staged(&staged.version).unwrap_or(false)
            {
                self.publish(
                    generation,
                    UpdateState::Ready {
                        version: staged.version,
                    },
                );
                return Ok(None);
            }
            if previous == UpdateState::Idle
                && !installation.extracted()
                && installation.staging_exists()
                && updater.preflight().is_ok()
                && let Some(staged) = updater.staged()?
                && updater.verified_staged(&staged.version).unwrap_or(false)
            {
                previous = UpdateState::Ready {
                    version: staged.version,
                };
            }
            let checking = if matches!(previous, UpdateState::Ready { .. }) {
                previous.clone()
            } else {
                UpdateState::Checking
            };
            if !self.publish(generation, checking) {
                return Ok(None);
            }
            let result = updater.check(etag.as_deref())?;
            self.checked(
                generation,
                installation,
                &updater,
                result,
                previous.clone(),
                etag,
            )
        });
        match result {
            Ok(etag) => etag,
            Err(error) => {
                let failed = failed(&error);
                let state = match self.snapshot().state {
                    ready @ UpdateState::Ready { .. } if installation.verify_origin().is_ok() => {
                        ready
                    }
                    _ => failed,
                };
                self.publish(generation, state);
                None
            }
        }
    }

    /// Applies the release check result on the current preference generation.
    fn checked(
        &self,
        generation: u64,
        installation: &launch::Installation,
        updater: &Updater,
        result: CheckOutcome,
        previous: UpdateState,
        etag: Option<String>,
    ) -> Result<Option<String>, crate::UpdateError> {
        match result {
            CheckOutcome::NotModified => {
                self.publish(generation, previous);
                Ok(etag)
            }
            CheckOutcome::UpToDate { etag } => {
                self.publish(generation, UpdateState::Idle);
                Ok(etag)
            }
            CheckOutcome::RolledBack { version, etag } => {
                self.publish(
                    generation,
                    UpdateState::RolledBack {
                        version: version.to_string(),
                    },
                );
                Ok(etag)
            }
            CheckOutcome::Available(available) => {
                if self.enabled_generation() != Some(generation) {
                    return Ok(None);
                }
                let version = available.version.to_string();
                {
                    let mut gate = self.gate();
                    if gate.stopped || gate.generation != generation {
                        return Ok(None);
                    }
                    gate.seen.insert(version.clone());
                    gate.available = Some(version.clone());
                }
                let blocked = if installation.extracted() {
                    Some(UpdateBlocked::ExtractedAppImage)
                } else {
                    installation.verify_origin()?;
                    updater.preflight().err().as_ref().map(blocked_reason)
                };
                if let Some(blocked) = blocked {
                    self.publish(generation, installation.blocked(blocked, version));
                    return Ok(None);
                }
                let ready = previous
                    == (UpdateState::Ready {
                        version: version.clone(),
                    })
                    && updater
                        .staged()?
                        .is_some_and(|staged| staged.version == version);
                if !ready && !updater.verified_staged(&version).unwrap_or(false) {
                    updater.download(&available, &mut |step| {
                        if self.download_step(generation, step) {
                            ControlFlow::Continue(())
                        } else {
                            ControlFlow::Break(())
                        }
                    })?;
                }
                self.publish(generation, UpdateState::Ready { version });
                Ok(available.etag)
            }
        }
    }

    /// Reports progress and lets a disabled or stopped worker cancel the download.
    fn download_step(&self, generation: u64, step: Step) -> bool {
        match step {
            Step::Downloading(progress) => self.publish(
                generation,
                UpdateState::Downloading {
                    progress: UpdateProgress {
                        downloaded: progress.received,
                        total: progress.total,
                    },
                },
            ),
            _ => self.enabled_generation() == Some(generation),
        }
    }

    /// Serializes an install or deferral. An admitted restart sends its hint before the swap.
    pub async fn install<G: FnOnce(bool) + Send + 'static>(
        self: &Arc<Self>,
        version: String,
        defer: bool,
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
            updates.install_held(version, defer, admit, || runtime.block_on(hint))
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
        let admission = if defer {
            None
        } else {
            let admission = admit()?;
            self.state.send_modify(|snapshot| {
                snapshot.state = UpdateState::Installing;
                snapshot.last_install_error = None;
            });
            Some(admission)
        };
        Ok((gate.generation, admission))
    }

    /// Saves the deferral or swaps the staged candidate under an exclusive operation lane.
    fn install_held<G: FnOnce(bool)>(
        &self,
        version: String,
        defer: bool,
        admit: impl FnOnce() -> Result<G, UpdateRestart>,
        hint: impl FnOnce(),
    ) -> UpdateRestart {
        let Some(installation) = self.installation.as_ref() else {
            return UpdateRestart::Unavailable;
        };
        let (generation, admission) = match self.reserve(&version, defer, admit) {
            Ok(reservation) => reservation,
            Err(result) => return result,
        };
        let installed = installation.updater().and_then(|updater| {
            let staged = updater
                .staged()?
                .filter(|staged| staged.version == version)
                .ok_or(crate::UpdateError::NothingStaged)?;
            if self.enabled_generation() != Some(generation) {
                return Err(crate::UpdateError::Cancelled);
            }
            if defer {
                installation.verify_origin()?;
                updater.defer_install(&staged)
            } else {
                hint();
                if self.enabled_generation() != Some(generation) {
                    return Err(crate::UpdateError::Cancelled);
                }
                installation
                    .install(&updater, &staged, || self.permit_swap(generation))
                    .map(drop)
                    .or_else(|error| self.settle_commit_error(&updater, error))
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
                    self.swap.send_replace(Swap::Idle);
                }
                self.install_failed(installation, generation, version, &error);
                UpdateRestart::Failed {
                    reason: INSTALL_ERROR.into(),
                }
            }
        }
    }

    /// Finishes the handoff if the candidate reached the install path despite a durability error.
    fn settle_commit_error(
        &self,
        updater: &Updater,
        error: crate::UpdateError,
    ) -> Result<(), crate::UpdateError> {
        let committing = *self.swap.borrow() == Swap::Committing;
        if committing && updater.other_candidate_installed().unwrap_or(false) {
            tracing::warn!(%error, "the candidate is installed, finishing the handoff");
            Ok(())
        } else {
            Err(error)
        }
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
                    reason: INSTALL_ERROR.into(),
                }
            };
        });
    }
}

/// Converts a preflight error to the UI's path-free reason.
const fn blocked_reason(blocked: &Blocked) -> UpdateBlocked {
    match blocked {
        Blocked::Translocated(_) => UpdateBlocked::Translocated,
        Blocked::NotWritable(_) => UpdateBlocked::NotWritable,
        Blocked::OtherVolume { .. } => UpdateBlocked::OtherVolume,
    }
}

/// Logs the underlying failure and returns a path-free update state.
fn failed(error: &crate::UpdateError) -> UpdateState {
    tracing::warn!(%error, "application update failed");
    UpdateState::Failed {
        reason: INSTALL_ERROR.into(),
    }
}

#[cfg(test)]
mod tests;
