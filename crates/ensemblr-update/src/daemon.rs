//! The update worker and install boundary shared by both daemons.

mod launch;
mod pair;

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ensemblr_base::build::UpdatePolicy;
use ensemblr_base::update::{
    UpdateBlocked, UpdateProgress, UpdateRestart, UpdateSnapshot, UpdateState,
};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::{App, Blocked, CheckOutcome, Installed, Outcome, Recovery, Staged, Step, Updater};

pub use launch::{Relaunch, watchdog_entry};
pub use pair::PairGate;

const CHECK_INTERVAL: Duration = Duration::from_hours(4);
const WATCH_TIMEOUT: Duration = Duration::from_secs(1);
const PAIR_SETTLE: Duration = Duration::from_secs(50);
const PAIR_POLL: Duration = Duration::from_secs(2);

/// One daemon's update state. The worker and install requests share one operation lane.
#[derive(Debug)]
pub struct Updates {
    installation: Option<launch::Installation>,
    state: watch::Sender<UpdateSnapshot>,
    gate: Mutex<Gate>,
    changed: Notify,
    operation: Arc<tokio::sync::Mutex<()>>,
    restart: watch::Sender<bool>,
}

#[derive(Debug, Default)]
struct Gate {
    generation: u64,
    stopped: bool,
    paired: Option<PairedInstall>,
    deferred_pair: Option<String>,
    opening_pair: Option<PairGate>,
}

#[derive(Debug)]
struct PairedInstall {
    gate: PairGate,
    install: Installed,
    version: String,
    at: Instant,
}

impl Updates {
    /// Discovers this build's installation and returns a worker with the initial preference.
    #[must_use]
    pub fn new(app: App, version: &str, enabled: bool) -> Arc<Self> {
        Self::with_policy(app, version, enabled, UpdatePolicy::built())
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
                state,
            })
            .0,
            gate: Mutex::default(),
            changed: Notify::new(),
            operation: Arc::default(),
            restart: watch::channel(false).0,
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
        if self.snapshot().automatic_updates == enabled {
            return;
        }
        gate.generation = gate.generation.wrapping_add(1);
        self.state.send_modify(|snapshot| {
            snapshot.automatic_updates = enabled;
            if self.installation.is_some() && snapshot.state != UpdateState::Installing {
                snapshot.state = UpdateState::Idle;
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
            let changed = snapshot.state != state;
            snapshot.state = state;
            changed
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
    /// A returned relaunch must happen after releasing the instance lock.
    #[must_use]
    pub fn prepare_start(&self) -> Option<Relaunch> {
        let installation = self.installation.as_ref()?;
        if !installation.staging_exists() {
            return None;
        }
        match self.prepare(installation, |updater, staged| {
            installation.install(updater, staged).map(drop)
        }) {
            Ok(relaunch) => relaunch,
            Err(error) => {
                self.set_state(failed(&error));
                None
            }
        }
    }

    /// Settles a prior swap, then installs any applicable deferred update under the current preference.
    fn prepare(
        &self,
        installation: &launch::Installation,
        install: impl FnOnce(&Updater, &Staged) -> Result<(), crate::UpdateError>,
    ) -> Result<Option<Relaunch>, crate::UpdateError> {
        let updater = installation.updater()?;
        let pairing = installation.pair_gate()?;
        let authorized = pairing.as_ref().is_none_or(PairGate::confirmed);
        let recover = if authorized {
            updater.recover()
        } else {
            updater.recover_unconfirmed()
        };
        if matches!(recover?, Recovery::Settled(Outcome::RolledBack { .. })) {
            return Ok(Some(installation.relaunch()));
        }
        if self.snapshot().automatic_updates
            && let Some(staged) = updater.deferred_install()?
        {
            if let Some(pair) = pairing.filter(|pair| pair.applies_to(&staged.version)) {
                if pair.committed() {
                    self.set_state(UpdateState::Ready {
                        version: staged.version.clone(),
                    });
                    self.gate().deferred_pair = Some(staged.version);
                }
                return Ok(None);
            }
            install(&updater, &staged)?;
            return Ok(Some(installation.relaunch()));
        }
        Ok(None)
    }

    /// The agreed version a prior app quit scheduled, eligible to rejoin coordination on this start.
    #[must_use]
    pub fn deferred_pair(&self) -> Option<String> {
        let state = self.gate();
        self.snapshot()
            .automatic_updates
            .then(|| state.deferred_pair.clone())
            .flatten()
    }

    /// Reports that this new daemon is listening; opens the UI when every required candidate answers.
    pub fn confirm_started(&self) {
        let Some(installation) = self
            .installation
            .as_ref()
            .filter(|path| path.staging_exists())
        else {
            return;
        };
        let confirmed = self.confirm(installation);
        match confirmed {
            Ok(true) => installation.open_app(),
            Ok(false) => {}
            Err(error) => self.set_state(failed(&error)),
        }
    }

    /// Confirms the running version immediately for a single app, or when both paired daemons are live.
    fn confirm(&self, installation: &launch::Installation) -> Result<bool, crate::UpdateError> {
        let updater = installation.updater()?;
        let (app, version) = installation.app_version();
        let Some(gate) = installation
            .pair_gate()?
            .filter(|gate| gate.applies_to(version))
        else {
            return updater.confirm_started();
        };
        if !updater.awaits_confirmation()? {
            return Ok(false);
        }
        if gate.started(app)? {
            let _confirmed = updater.confirm_started()?;
            return Ok(true);
        }
        self.gate().opening_pair = Some(gate);
        Ok(false)
    }

    /// Completes a paired startup after the other daemon has reported that it is serving.
    fn finish_start_confirmation(&self) {
        let mut gate = self.gate();
        let Some(pair) = &gate.opening_pair else {
            return;
        };
        if !pair.committed() {
            gate.opening_pair = None;
            return;
        }
        if pair.confirmed()
            && let Some(installation) = &self.installation
        {
            match installation
                .updater()
                .and_then(|updater| updater.confirm_started())
            {
                Ok(_) => {
                    gate.opening_pair = None;
                    installation.open_app();
                }
                Err(error) => self.set_state(failed(&error)),
            }
        }
    }

    /// Starts the single update worker if this installation can update itself.
    #[must_use]
    pub fn spawn(self: &Arc<Self>, mut stopping: watch::Receiver<bool>) -> Option<JoinHandle<()>> {
        self.installation.as_ref()?;
        let updates = Arc::clone(self);
        Some(tokio::spawn(async move {
            let mut timer = tokio::time::interval(CHECK_INTERVAL);
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut paired = tokio::time::interval(PAIR_POLL);
            paired.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut etag = None;
            loop {
                tokio::select! {
                    biased;
                    _ = stopping.changed() => break,
                    () = updates.changed.notified() => etag = None,
                    _ = timer.tick() => {}
                    _ = paired.tick() => {
                        let worker = Arc::clone(&updates);
                        if let Err(error) = tokio::task::spawn_blocking(move || {
                            worker.finish_start_confirmation();
                            worker.settle_pair();
                        }).await {
                            tracing::warn!(%error, "couldn't settle the paired update");
                        }
                        continue;
                    }
                }
                let Some(generation) = updates.enabled_generation() else {
                    continue;
                };
                let lane = updates.operation.lock().await;
                let worker = Arc::clone(&updates);
                etag = tokio::task::spawn_blocking(move || worker.check(generation, etag))
                    .await
                    .unwrap_or_else(|error| {
                        tracing::warn!(%error, "the update worker failed");
                        None
                    });
                drop(lane);
            }
        }))
    }

    /// Invalidates pending work so the blocking download can end during daemon shutdown.
    pub fn stop(&self) {
        self.gate().stopped = true;
    }

    /// Resolves a local pair swap from the durable receipt or rolls it back after the pair window.
    fn settle_pair(&self) {
        let mut state = self.gate();
        let Some(paired) = state.paired.as_ref() else {
            return;
        };
        if paired.gate.committed() {
            self.restart.send_replace(true);
            return;
        }
        if paired.at.elapsed() >= PAIR_SETTLE && !paired.gate.close_confirmation().unwrap_or(false)
        {
            match paired.install.undo_swap() {
                Ok(_) => {
                    self.set_state(UpdateState::RolledBack {
                        version: paired.version.clone(),
                    });
                    state.paired = None;
                }
                Err(error) => {
                    tracing::warn!(%error, "paired rollback will be retried by the watchdog");
                }
            }
        }
    }

    /// Restarts a paired daemon when the coordinator's durable receipt authorizes it.
    pub fn finish_pair(&self, gate: &PairGate) {
        if gate.committed() && self.snapshot().state == UpdateState::Installing {
            self.restart.send_replace(true);
        }
    }

    /// Records a turn starting under the same gate that checks for idle work before a swap.
    pub fn before_turn(&self, start: impl FnOnce()) -> bool {
        let _gate = self.gate();
        if self.snapshot().state == UpdateState::Installing {
            return false;
        }
        start();
        true
    }

    /// Waits for a committed install, returning the launch command for after daemon shutdown.
    pub async fn restart_due(&self) -> Relaunch {
        let mut requested = self.restart.subscribe();
        let _ready = requested.wait_for(|ready| *ready).await;
        self.installation
            .as_ref()
            .map(launch::Installation::relaunch)
            .unwrap_or_default()
    }

    /// Checks and stages one update, retaining the `ETag` only after a complete check.
    fn check(&self, generation: u64, etag: Option<String>) -> Option<String> {
        let installation = self.installation.as_ref()?;
        let mut previous = self.snapshot().state;
        if previous == UpdateState::Installing || self.enabled_generation() != Some(generation) {
            return etag;
        }
        let result = installation.updater().and_then(|updater| {
            if previous == UpdateState::Idle
                && installation.staging_exists()
                && updater.preflight().is_ok()
                && let Some(staged) = updater.staged()?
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
                    ready @ UpdateState::Ready { .. } => ready,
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
                if let Err(blocked) = updater.preflight() {
                    self.publish(
                        generation,
                        installation.blocked(blocked_reason(&blocked), version),
                    );
                    return Ok(None);
                }
                let existing = updater.staged()?.filter(|staged| staged.version == version);
                if existing.is_none() {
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

    /// Serializes an install request, acquiring `admit` only when the staged version matches.
    pub async fn install<G: FnOnce(bool) + Send + 'static>(
        self: &Arc<Self>,
        version: String,
        defer: bool,
        pair: Option<PairGate>,
        admit: impl FnOnce() -> Result<G, UpdateRestart> + Send + 'static,
    ) -> UpdateRestart {
        if self.installation.is_none() || self.enabled_generation().is_none() {
            return UpdateRestart::Unavailable;
        }
        let lane = Arc::clone(&self.operation).lock_owned().await;
        let updates = Arc::clone(self);
        match tokio::task::spawn_blocking(move || {
            let _lane = lane;
            updates.install_held(version, defer, pair, admit)
        })
        .await
        {
            Ok(result) => result,
            Err(error) => UpdateRestart::Failed {
                reason: error.to_string(),
            },
        }
    }

    /// Checks the latest state and stages or commits the requested install under the operation gate.
    fn install_held<G: FnOnce(bool)>(
        &self,
        version: String,
        defer: bool,
        pair: Option<PairGate>,
        admit: impl FnOnce() -> Result<G, UpdateRestart>,
    ) -> UpdateRestart {
        let mut gate = self.gate();
        let Some(installation) = self.installation.as_ref() else {
            return UpdateRestart::Unavailable;
        };
        let snapshot = self.snapshot();
        if gate.stopped || !snapshot.automatic_updates || snapshot.state == UpdateState::Installing
        {
            return UpdateRestart::Unavailable;
        }
        if snapshot.state
            != (UpdateState::Ready {
                version: version.clone(),
            })
        {
            return UpdateRestart::Stale;
        }
        let admitted = match admit() {
            Ok(guard) => guard,
            Err(result) => return result,
        };
        let installed = installation.updater().and_then(|updater| {
            let staged = updater
                .staged()?
                .filter(|staged| staged.version == version)
                .ok_or(crate::UpdateError::NothingStaged)?;
            installation.set_pair_gate(pair.as_ref())?;
            if defer {
                return updater.defer_install(&staged).map(|()| None);
            }
            self.set_state(UpdateState::Installing);
            installation.install(&updater, &staged).map(Some)
        });
        admitted(installed.is_ok() && !defer);
        match installed {
            Ok(installed) => {
                if installed.is_some() {
                    gate.deferred_pair = None;
                }
                match (installed, pair) {
                    (Some(install), Some(pair)) => {
                        gate.paired = Some(PairedInstall {
                            gate: pair,
                            install,
                            version,
                            at: Instant::now(),
                        });
                    }
                    (Some(_), None) => {
                        self.restart.send_replace(true);
                    }
                    (None, _) => {}
                }
                UpdateRestart::Accepted
            }
            Err(error) => {
                let state = match &error {
                    crate::UpdateError::SwapUnsupported => {
                        installation.blocked(UpdateBlocked::SwapUnsupported, version)
                    }
                    crate::UpdateError::Blocked(blocked) => {
                        installation.blocked(blocked_reason(blocked), version)
                    }
                    _ => failed(&error),
                };
                self.set_state(state);
                UpdateRestart::Failed {
                    reason: "The application update failed. See the daemon log for details.".into(),
                }
            }
        }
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
        reason: "The application update failed. See the daemon log for details.".into(),
    }
}

#[cfg(test)]
mod tests;
