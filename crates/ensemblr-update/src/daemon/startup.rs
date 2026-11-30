//! Startup recovery and confirmation before admitting work.

use super::{Relaunch, Updates, failed, launch};
use crate::{Outcome, Recovery, Staged, Updater};
use ensemblr_base::update::{UpdateBlocked, UpdateState};

impl Updates {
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
        if installation.stale_image() {
            return Ok(Some(installation.relaunch()));
        }
        if !self.startup_staging(installation) {
            return Ok(None);
        }
        match self.prepare(installation, |updater, staged| {
            installation
                .install(updater, staged, || {
                    permit_swap() && self.preference_allows_swap()
                })
                .map(drop)
        }) {
            Err(error) if !installation.swap_in_progress() => {
                self.set_state(failed(&error));
                Ok(None)
            }
            result => result,
        }
    }

    /// Settles a prior swap, then installs any applicable deferred update under the current preference.
    pub(super) fn prepare(
        &self,
        installation: &launch::Installation,
        install: impl FnOnce(&Updater, &Staged) -> Result<(), crate::UpdateError>,
    ) -> Result<Option<Relaunch>, crate::UpdateError> {
        let updater = installation.updater()?;
        if let Some(candidate) = updater.installed_candidate()? {
            if candidate != installation.config.current_version {
                return Ok(Some(installation.relaunch()));
            }
            match updater.candidate_attempt()? {
                crate::updater::CandidateAttempt::Relaunch => {
                    return Ok(Some(installation.relaunch()));
                }
                crate::updater::CandidateAttempt::Supervised => {}
                crate::updater::CandidateAttempt::Retry(args, old) => {
                    if let Err(error) = installation.spawn_watchdog(&args, &candidate, &old) {
                        tracing::warn!(%error, "couldn't restart the update watchdog");
                    }
                }
            }
            self.gate().pending_confirmation = true;
            return Ok(None);
        }
        match updater.recover_for_daemon()? {
            Recovery::Settled(Outcome::RolledBack { .. }) => {
                return Ok(Some(installation.relaunch()));
            }
            Recovery::InFlight if !installation.config.install_path.try_exists()? => {
                return Err(crate::UpdateError::InstallPending);
            }
            _ => {}
        }
        if let Err(error) = updater.check_history() {
            self.set_state(failed(&error.into()));
            return Ok(None);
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

    /// Leaves updater I/O out of startup when staging belongs to another user or is read-only.
    fn startup_staging(&self, installation: &launch::Installation) -> bool {
        if installation.extracted() {
            return false;
        }
        match installation.staging_writable() {
            Ok(writable) => writable,
            Err(error) => {
                tracing::warn!(%error, "update staging is not writable");
                self.set_state(UpdateState::Blocked {
                    reason: UpdateBlocked::NotWritable,
                    version: None,
                    release_url: None,
                });
                false
            }
        }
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
        if !self.startup_staging(installation) {
            return Ok(false);
        }
        let pending = self.gate().pending_confirmation;
        let confirmed = match installation
            .updater()
            .and_then(|updater| updater.confirm_started())
        {
            Ok(confirmed) => confirmed,
            Err(error) if pending || installation.swap_in_progress() => return Err(error),
            Err(error) => {
                self.set_state(failed(&error));
                return Ok(false);
            }
        };
        if pending && !confirmed {
            return Err(crate::UpdateError::InstallSuperseded);
        }
        if confirmed {
            self.gate().pending_confirmation = false;
        }
        Ok(confirmed)
    }
}
