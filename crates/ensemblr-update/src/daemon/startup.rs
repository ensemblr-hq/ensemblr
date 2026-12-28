//! Startup probation and confirmation before the daemon admits work.
//!
//! Both instance locks serialize attempts with the writer and failed exec
//! recovery. The install lock serializes marker and identity checks with
//! exchanges. After releasing the instance locks, a racing start can claim
//! or confirm the candidate. Failed exec recovery reacquires those locks
//! and compares the entire unclaimed marker, so it cannot undo that start.
//! A crash before claiming changes neither the marker nor the backup.
//! After rollback both racing starts address the restored copy and the
//! instance locks exclude a second writer.
//!
//! Only matching store formats allow rollback. A foreign instance can
//! migrate an older store to the same format the backup uses, even if it
//! starts while the marker is being deleted. A different format has no
//! probation or rollback and can require a fixed release installed by hand.
//! A foreign instance can migrate before the exchange is durable. After a
//! crash that restores the original names, its store can remain unreadable
//! until the owner finishes the exchange or the release is reinstalled.
//! A candidate failing before its own code runs after a successful staged
//! check cannot roll itself back automatically.
//!
//! During probation a foreign instance can persist an event the backup
//! cannot replay. That may hide the affected Workspace or Task until a
//! later update. The rollback itself never touches its store. Ordinary
//! writes still apply: Concierge Sync removals (sync/removal.rs) honor a
//! user's deletion, stream moves and takeovers (store/copy.rs) preserve
//! payloads in the copy atomically with tombstoning the originals, and an
//! Ensemblr personal-setting write (store/rows.rs) replaces that setting.
//!
//! The copies used for the decision are privately staged and rechecked before
//! exchange. A process of this same user replacing bytes between verification
//! and the runtime opening the image is outside this boundary. It could also
//! replace the user's installed application directly.

use std::sync::mpsc;
use std::time::Duration;

use ensemblr_base::update::{UpdateBlocked, UpdateState};

use super::{Relaunch, Updates, checking::temporary_stage_error, failed, launch};
use crate::install::Installed;
use crate::marker::Marker;
use crate::{UpdateError, Updater};

#[cfg(test)]
mod tests;

const START_LIMIT: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub(super) struct Probation {
    installed: Installed,
    timer: Option<mpsc::Sender<()>>,
}

impl Probation {
    /// Starts a deadline for a rollback-capable candidate with a durable attempt.
    fn new(installed: Installed, limit: Duration) -> Self {
        let timer = installed.marker.rollback.then(|| {
            let (cancel, deadline) = mpsc::channel();
            std::thread::spawn(move || {
                if deadline.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
                    std::process::exit(1);
                }
            });
            cancel
        });
        Self { installed, timer }
    }
}

impl Updates {
    /// Recovers the owned marker and installs deferred work before any store opens.
    /// Calls `permit_swap` before exchanging copies. Returns a relaunch when
    /// startup must continue in a different copy.
    ///
    /// # Errors
    ///
    /// The active transaction could not record an attempt or recover safely.
    pub fn prepare_start(
        &self,
        permit_swap: impl Fn() -> bool,
    ) -> Result<Option<Relaunch>, UpdateError> {
        let Some(installation) = &self.installation else {
            return Ok(None);
        };
        if installation.extracted() || !installation.staging_exists() {
            return Ok(None);
        }
        if let Err(error) = installation.staging_owned() {
            self.block_staging(&error);
            return Ok(None);
        }
        let updater = match installation.updater() {
            Ok(updater) => updater,
            Err(error) => {
                self.set_state(failed(&error));
                return Ok(None);
            }
        };
        if let Some(relaunch) =
            self.prepare_owned(installation, &updater, &permit_swap, boot_id, START_LIMIT)?
        {
            return Ok(Some(relaunch));
        }
        if self.gate().probation.is_some() {
            return Ok(None);
        }
        if matches!(
            self.snapshot().state,
            UpdateState::Blocked { .. } | UpdateState::Failed { .. }
        ) {
            return Ok(None);
        }
        if let Err(error) = installation.staging_writable() {
            self.block_staging(&error);
            return Ok(None);
        }
        if !self.snapshot().automatic_updates {
            return Ok(None);
        }
        self.prepare_deferred(installation, &updater, |staged| {
            installation.install(&updater, staged, false, || {
                self.preference_allows_swap() && permit_swap()
            })
        })
    }

    /// Reports why staging cannot be used after `error`, while allowing startup.
    fn block_staging(&self, error: &std::io::Error) {
        tracing::warn!(%error, "update staging is unavailable");
        let state = if super::staging_refusal(error) {
            UpdateState::Blocked {
                reason: UpdateBlocked::NotWritable,
                version: None,
                release_url: None,
            }
        } else {
            UpdateState::Failed {
                reason: super::INSTALL_ERROR.into(),
            }
        };
        self.set_state(state);
    }

    /// Handles the owned transaction under the install lock or leaves other instances alone.
    fn prepare_owned(
        &self,
        installation: &launch::Installation,
        updater: &Updater,
        permit_swap: &impl Fn() -> bool,
        boot_id: impl FnOnce() -> String,
        limit: Duration,
    ) -> Result<Option<Relaunch>, UpdateError> {
        let Some(owner) = &installation.owner else {
            return Ok(None);
        };
        let lock = match updater.layout.lock() {
            Ok(lock) => lock,
            Err(error) => {
                self.block_staging(&error);
                return Ok(None);
            }
        };
        let layout = &updater.layout;
        let Some(installed) = (match Installed::owned(layout.clone(), owner, &lock) {
            Ok(installed) => installed,
            Err(error) => {
                self.block_staging(&error);
                return Ok(None);
            }
        }) else {
            return Ok(None);
        };
        let original = match installed.matches_backup(layout.install_path()) {
            Ok(original) => original,
            Err(error) => {
                self.set_state(failed(&error.into()));
                return Ok(None);
            }
        };
        if original {
            if let Err(error) = installed.verify_original_at_install_path() {
                self.set_state(failed(&error));
                return Ok(None);
            }
            if self.settle_original(&installed, &lock) {
                return Ok(None);
            }
            drop(lock);
            return self.finish_exchange(installation, updater, &installed, permit_swap);
        }
        match installed.matches_candidate() {
            Ok(true) => self.prepare_candidate(installation, installed, &lock, boot_id, limit),
            Ok(false) => {
                self.clear_inactive(&lock);
                Ok(None)
            }
            Err(error) => {
                self.set_state(failed(&error.into()));
                Ok(None)
            }
        }
    }

    /// Verifies `installed` for `installation` under `lock`. Uses `boot_id`
    /// and `limit` to decide between probation and rollback, returning a relaunch
    /// for a stale daemon or a restored copy.
    ///
    /// # Errors
    ///
    /// Required probation state or rollback recovery could not be completed.
    fn prepare_candidate(
        &self,
        installation: &launch::Installation,
        mut installed: Installed,
        lock: &crate::layout::LockGuard,
        boot_id: impl FnOnce() -> String,
        limit: Duration,
    ) -> Result<Option<Relaunch>, UpdateError> {
        if let Err(error) = installed.verify_installed() {
            tracing::warn!(%error, "installed update verification failed");
            self.set_state(failed(&error));
            if inconclusive_verification(&error) {
                return Ok(None);
            }
            return self.recovery_result(self.recover_failed_candidate(
                installation,
                &installed,
                lock,
            ));
        }
        if installed.marker.version != installation.config.current_version {
            return Self::handover_stale(installation, &installed);
        }
        if installed.marker.rollback {
            let boot = boot_id();
            if installed.marker.rolling_back || installed.marker.attempt.as_ref() == Some(&boot) {
                return self.recovery_result(self.restore(installation, &installed, lock));
            }
            installed.marker.attempt = Some(boot);
            lock.arm(&installed.marker)?;
        }
        installed.sync_copies()?;
        self.gate().probation = Some(Probation::new(installed, limit));
        Ok(None)
    }

    /// Restores a verified compatible backup after a permanent candidate failure.
    /// `installed` and `lock` identify the transaction; `installation` supplies
    /// the backup self-check and relaunch. Temporary failures keep the record.
    ///
    /// # Errors
    ///
    /// Returns an error if the record changes or recovery cannot verify a restored original.
    fn recover_failed_candidate(
        &self,
        installation: &launch::Installation,
        installed: &Installed,
        lock: &crate::layout::LockGuard,
    ) -> Result<Option<Relaunch>, UpdateError> {
        installed.recheck(lock)?;
        if installed.marker.rollback {
            match installed.verify_backup(lock, |path| installation.inspect(path)) {
                Ok(backup) => {
                    return self.rollback_or_relaunch(installation, installed, lock, &backup);
                }
                Err(error)
                    if inconclusive_verification(&error) && !missing_backup(installed, &error) =>
                {
                    return Err(error);
                }
                Err(error) => {
                    tracing::warn!(%error, "retiring an update whose candidate and backup cannot be used");
                }
            }
        }
        installed.recheck(lock)?;
        self.clear_inactive(lock);
        Ok(None)
    }

    /// Publishes a recovery `result` failure and keeps the current daemon serving.
    /// Returns any verified relaunch from a successful recovery.
    ///
    /// # Errors
    ///
    /// An exchange left a copy that could not be verified in place.
    fn recovery_result(
        &self,
        result: Result<Option<Relaunch>, UpdateError>,
    ) -> Result<Option<Relaunch>, UpdateError> {
        match result {
            Err(error) if error.after_exchange() => Err(error),
            Err(error) => {
                tracing::warn!(%error, "update recovery remains pending while the daemon serves");
                self.set_state(failed(&error));
                Ok(None)
            }
            result => result,
        }
    }

    /// Rolls back `installed` under `lock` using its verified `backup` stamp.
    /// Returns a relaunch for `installation` once the original verifies in place,
    /// even when recording history or clearing the marker failed.
    ///
    /// # Errors
    ///
    /// Returns a rollback failure when the original cannot be verified in place.
    fn rollback_or_relaunch(
        &self,
        installation: &launch::Installation,
        installed: &Installed,
        lock: &crate::layout::LockGuard,
        backup: &crate::inspect::CopyStamp,
    ) -> Result<Option<Relaunch>, UpdateError> {
        if let Err(error) = installed.rollback(lock, backup) {
            if installed.verify_original_at_install_path().is_err() {
                return Err(
                    if error.after_exchange() || !installed.matches_candidate().unwrap_or(false) {
                        UpdateError::AfterExchange(Box::new(error))
                    } else {
                        error
                    },
                );
            }
            tracing::warn!(%error, "relaunching the verified original with rollback settlement pending");
            self.set_state(failed(&error));
        }
        Ok(Some(installation.relaunch(None)))
    }

    /// Settles an installed original under `lock`. Returns false when
    /// `installed` represents a format-changing update still to finish.
    /// A sync, history or cleanup failure leaves settlement for the next start
    /// while the already verified original serves.
    fn settle_original(&self, installed: &Installed, lock: &crate::layout::LockGuard) -> bool {
        if installed.marker.rolling_back {
            if let Err(error) = finish_rollback_history(installed, lock) {
                tracing::warn!(%error, "serving the verified original with settlement pending");
                self.set_state(failed(&error));
            }
            return true;
        }
        if !installed.marker.rollback {
            return false;
        }
        self.clear_inactive(lock);
        true
    }

    /// Retries history for this installation's restored original under the updater's install lock.
    /// Returns read or verification errors without clearing the recovery marker.
    pub(super) fn retry_rollback_history(
        installation: &launch::Installation,
        updater: &Updater,
    ) -> Result<(), UpdateError> {
        let Some(owner) = &installation.owner else {
            return Ok(());
        };
        if installation.extracted() || !installation.staging_exists() {
            return Ok(());
        }
        let lock = updater.layout.lock()?;
        let Some(installed) = Installed::owned(updater.layout.clone(), owner, &lock)?
            .filter(|installed| installed.marker.rolling_back)
        else {
            return Ok(());
        };
        if installed.matches_backup(updater.layout.install_path())? {
            installed.verify_original_at_install_path()?;
            finish_rollback_history(&installed, &lock)?;
        }
        Ok(())
    }

    /// Clears an inactive marker when possible and otherwise reports the staging block.
    fn clear_inactive(&self, lock: &crate::layout::LockGuard) {
        if let Err(error) = lock.clear() {
            self.block_staging(&error);
        }
    }

    /// Returns a handoff when this `installation` is running the old version
    /// and the candidate for `installed` is already at the install path.
    ///
    /// # Errors
    ///
    /// Returns an error if the installed candidate cannot be verified or synced.
    fn handover_stale(
        installation: &launch::Installation,
        installed: &Installed,
    ) -> Result<Option<Relaunch>, UpdateError> {
        if installed.marker.old_version != installation.config.current_version {
            return Ok(None);
        }
        installed.sync_copies()?;
        Ok(Some(installation.relaunch(None)))
    }

    /// Finishes the original owner's format-changing install after recovery.
    fn finish_exchange(
        &self,
        installation: &launch::Installation,
        updater: &Updater,
        installed: &Installed,
        permit_swap: &impl Fn() -> bool,
    ) -> Result<Option<Relaunch>, UpdateError> {
        if !self.preference_allows_swap() || !self.snapshot().automatic_updates {
            return Ok(None);
        }
        let result = installation.finish_install(updater, installed, None, || {
            self.preference_allows_swap() && permit_swap()
        });
        match result {
            Ok(()) => Ok(Some(installation.relaunch(None))),
            Err(error) if error.after_exchange() => Err(error),
            Err(error) => {
                self.set_state(failed(&error));
                Ok(None)
            }
        }
    }

    /// Resolves `installed`'s due rollback for `installation` under `lock`.
    /// Returns a relaunch for a verified backup. A missing backup or one that
    /// fails its self-check retires the marker. Other backup check errors let
    /// the reverified candidate serve with the marker unchanged, so a new boot
    /// can claim probation unless a rollback exchange was already marked.
    ///
    /// # Errors
    ///
    /// The candidate or transaction no longer verifies, or rollback cannot
    /// leave a verified original in place.
    fn restore(
        &self,
        installation: &launch::Installation,
        installed: &Installed,
        lock: &crate::layout::LockGuard,
    ) -> Result<Option<Relaunch>, UpdateError> {
        installed.recheck(lock)?;
        let backup = match installed.verify_backup(lock, |path| installation.inspect(path)) {
            Ok(backup) => backup,
            Err(error) if missing_backup(installed, &error) => {
                installed.recheck(lock)?;
                tracing::warn!(%error, "the backup cannot be verified, so the update cannot roll back");
                self.clear_inactive(lock);
                return Ok(None);
            }
            Err(error) => {
                installed.recheck(lock)?;
                installed.verify_installed()?;
                tracing::warn!(%error, "serving the verified update because the backup is unusable");
                let failure = failed(&error);
                let mut gate = self.gate();
                gate.rollback_failure = Some((installed.marker.id.clone(), failure.clone()));
                self.set_state(failure);
                return Ok(None);
            }
        };
        self.rollback_or_relaunch(installation, installed, lock, &backup)
    }

    /// Clears and returns the tracked rollback failure when `layout` no longer
    /// contains that transaction. A marker read failure leaves it visible.
    pub(super) fn clear_resolved_rollback(
        &self,
        layout: &crate::layout::Layout,
    ) -> Option<UpdateState> {
        let mut gate = self.gate();
        let (id, failure) = gate.rollback_failure.as_ref()?;
        if !crate::marker::read(&layout.marker())
            .is_ok_and(|marker| marker.is_none_or(|marker| marker.id != *id))
        {
            return None;
        }
        if self.snapshot().state == *failure {
            self.set_state(UpdateState::Idle);
        }
        gate.rollback_failure.take().map(|(_, failure)| failure)
    }

    /// Uses `install` on the deferred copy found by `updater` and returns
    /// a relaunch for `installation` if it succeeds. Publishes any refusal.
    ///
    /// # Errors
    ///
    /// Returns an install failure after an exchange may have changed the running copy.
    pub(super) fn prepare_deferred(
        &self,
        installation: &launch::Installation,
        updater: &Updater,
        install: impl FnOnce(&crate::Staged) -> Result<Installed, UpdateError>,
    ) -> Result<Option<Relaunch>, UpdateError> {
        let staged = match updater.deferred_install() {
            Ok(Some(staged)) => staged,
            Ok(None) => return Ok(None),
            Err(error) => {
                self.set_state(failed(&error));
                return Ok(None);
            }
        };
        match install(&staged) {
            Ok(installed) => Ok(Some(installation.relaunch(Some(installed)))),
            Err(error)
                if error.after_exchange()
                    || updater.other_candidate_installed().unwrap_or(false) =>
            {
                Err(error)
            }
            Err(error) => {
                if !matches!(error, UpdateError::Cancelled)
                    && !temporary_stage_error(&error)
                    && let Err(cleanup) = updater.forget_deferred(&staged.version)
                {
                    tracing::warn!(%cleanup, "couldn't clear the failed deferred update");
                }
                self.set_state(failed(&error));
                Ok(None)
            }
        }
    }

    /// Confirms once the socket is ready, or clears probation on a clean stop.
    /// A confirmation failure never stops service for a compatible store.
    pub fn confirm_started(&self, stopping: bool) {
        self.confirm_started_with(stopping, launch::Installation::open_app);
    }

    /// Clears the probation attempt when `stopping` is true. Otherwise confirms
    /// the update and calls `reopen` if a desktop restart was requested.
    pub(super) fn confirm_started_with(
        &self,
        stopping: bool,
        reopen: impl FnOnce(&launch::Installation, Option<crate::marker::DesktopProcess>),
    ) {
        let Some(probation) = self.gate().probation.take() else {
            return;
        };
        let installed = &probation.installed;
        let result = if stopping {
            clear_attempt(installed)
        } else {
            confirm(installed)
        };
        drop(probation.timer);
        if let Err(error) = &result {
            tracing::warn!(%error, "couldn't settle application update confirmation");
            if !stopping && let Err(error) = clear_attempt(installed) {
                tracing::warn!(%error, "couldn't clear the update attempt after confirmation failed");
            }
        }
        if !stopping
            && result.is_ok()
            && installed.marker.reopen
            && let Some(installation) = &self.installation
        {
            reopen(installation, installed.marker.desktop);
        }
    }
}

/// Syncs the restored copy under `lock` and clears the marker once history is durable.
/// A failed history write leaves the marker for the next check or start.
fn finish_rollback_history(
    installed: &Installed,
    lock: &crate::layout::LockGuard,
) -> Result<(), UpdateError> {
    installed.sync_copies()?;
    if let Err(error) = crate::transaction::record_rolled_back(lock, &installed.marker) {
        tracing::warn!(%error, "serving the restored copy with rollback history pending");
        return Ok(());
    }
    lock.clear()?;
    Ok(())
}

/// Whether `error` establishes that the backup itself is absent or cannot report its version.
fn missing_backup(installed: &Installed, error: &UpdateError) -> bool {
    matches!(error, UpdateError::InstalledSelfCheck(_))
        || matches!(error, UpdateError::Io(error) if error.kind() == std::io::ErrorKind::NotFound)
            && installed
                .marker
                .incoming
                .symlink_metadata()
                .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

/// Removes the marker durably before deleting the old copy in the background.
fn confirm(installed: &Installed) -> Result<(), UpdateError> {
    let lock = installed.layout.lock()?;
    installed.recheck(&lock)?;
    installed.sync_copies()?;
    lock.clear()?;
    let installed = installed.clone();
    std::thread::spawn(move || {
        if let Ok(lock) = installed.layout.lock()
            && let Err(error) = installed.remove_backup(&lock)
        {
            tracing::warn!(%error, "couldn't remove the old application copy");
        }
    });
    Ok(())
}

/// Deletes only this probation's attempt under the install lock.
fn clear_attempt(installed: &Installed) -> Result<(), UpdateError> {
    if installed.marker.attempt.is_none() {
        return Ok(());
    }
    let lock = installed.layout.lock()?;
    installed.recheck(&lock)?;
    let cleared = Marker {
        attempt: None,
        ..installed.marker.clone()
    };
    lock.arm(&cleared)?;
    Ok(())
}

/// Returns the boot identity, falling back to a stable unknown value.
fn boot_id() -> String {
    boot_id_from_os()
        .filter(|id| !id.trim().is_empty())
        .map_or_else(|| "unknown".to_owned(), |id| id.trim().to_owned())
}

#[cfg(target_os = "linux")]
/// Reads this boot's kernel identifier.
fn boot_id_from_os() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()
}

#[cfg(target_os = "macos")]
/// Reads this boot's kernel identifier with a short command deadline.
fn boot_id_from_os() -> Option<String> {
    use std::io::Read as _;
    use std::process::{Command, Stdio};
    use std::time::Instant;
    let start = Instant::now();
    let mut child = Command::new("/usr/sbin/sysctl")
        .args(["-n", "kern.bootsessionuuid"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let mut id = String::new();
                child
                    .stdout
                    .take()?
                    .take(128)
                    .read_to_string(&mut id)
                    .ok()?;
                return Some(id);
            }
            Ok(None) if start.elapsed() < Duration::from_secs(1) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// Whether a verification `error` leaves the copy's validity unknown.
fn inconclusive_verification(error: &UpdateError) -> bool {
    #[cfg(target_os = "macos")]
    if let UpdateError::Mac(error) = error {
        return !error.rejects_candidate();
    }
    temporary_stage_error(error) || matches!(error, UpdateError::Io(_))
}
