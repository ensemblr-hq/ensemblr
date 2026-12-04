//! Feed checks and stage publication after the release has been identified,
//! and the check the user asks for.

use std::ops::ControlFlow;
use std::sync::atomic::Ordering;
use std::time::Duration;

use ensemblr_base::update::{UpdateBlocked, UpdateProgress, UpdateSnapshot, UpdateState};

use super::{Updates, blocked_reason, failed, launch, staging_refusal};
use crate::{Available, CheckOutcome, Step, UpdateError, Updater};

/// How long a check the user asked for may run before [`Updates::check_now`]
/// answers with the state it reached: a download keeps going after it.
const CHECK_WAIT: Duration = Duration::from_secs(30);

impl Updates {
    /// Wakes the check worker for the user and waits, at most
    /// [`CHECK_WAIT`], for the check it wakes to end: one that begins after
    /// this call, never one already under way. Answers at once while
    /// automatic updates are off or this copy can't update itself, since
    /// the worker then checks nothing.
    ///
    /// Returns the snapshot that check left, even when another has begun
    /// since: `Idle` when nothing newer was found, `Failed` when the feed
    /// couldn't be read, or the offer or download it found. Past the wait it
    /// returns the current snapshot, which shows the work still under way.
    pub async fn check_now(&self) -> UpdateSnapshot {
        if self.installation.is_none() || self.enabled_generation().is_none() {
            return self.snapshot();
        }
        let mut ended = self.checks.subscribe();
        let woken = self.begun.load(Ordering::SeqCst).wrapping_add(1);
        self.check_soon();
        let waited =
            tokio::time::timeout(CHECK_WAIT, ended.wait_for(|(count, _)| *count >= woken)).await;
        let left = match waited {
            Ok(Ok(checked)) => Some(checked.1.clone()),
            _ => None,
        };
        left.unwrap_or_else(|| self.snapshot())
    }

    /// Retries rollback history, then checks and stages one update for `generation`.
    /// Keeps the supplied `etag` only after a complete check.
    pub(super) fn check(&self, generation: u64, etag: Option<String>) -> Option<String> {
        let installation = self.installation.as_ref()?;
        let previous = self.snapshot().state;
        if previous == UpdateState::Installing || self.enabled_generation() != Some(generation) {
            return etag;
        }
        let result = installation.updater().and_then(|updater| {
            self.check_release(generation, installation, &updater, previous, etag)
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

    /// Reconciles recovery and checks the feed for `generation` using
    /// `installation` and `updater`. Uses `previous` to retain or recover the
    /// offer and returns the new `etag` when it can be reused on the next check.
    ///
    /// # Errors
    ///
    /// Returns feed, staging or download errors that prevent completing the check.
    fn check_release(
        &self,
        generation: u64,
        installation: &launch::Installation,
        updater: &Updater,
        previous: UpdateState,
        etag: Option<String>,
    ) -> Result<Option<String>, UpdateError> {
        let checking = if matches!(previous, UpdateState::Ready { .. }) {
            previous.clone()
        } else {
            UpdateState::Checking
        };
        if !self.publish(generation, checking) {
            return Ok(None);
        }
        if let Err(error) = Self::retry_rollback_history(installation, updater) {
            tracing::warn!(%error, "couldn't settle pending rollback history");
        }
        let resolved = self.clear_resolved_rollback(&updater.layout);
        let previous = if resolved.as_ref() == Some(&previous) {
            UpdateState::Idle
        } else {
            previous
        };
        let result = updater.check_feed(etag.as_deref());
        if self.publish_pending(generation, installation, updater)? {
            return Ok(None);
        }
        let previous = restore_ready_offer(installation, updater, previous)?;
        self.checked(generation, installation, updater, result?, previous, etag)
    }

    /// Publishes a pending or deferred version for `generation` and returns
    /// whether it found one.
    ///
    /// Uses `installation` for pending recovery and `updater` for the staged
    /// artifact.
    ///
    /// # Errors
    ///
    /// Returns local errors that prevent checking a pending or deferred offer.
    fn publish_pending(
        &self,
        generation: u64,
        installation: &launch::Installation,
        updater: &Updater,
    ) -> Result<bool, UpdateError> {
        if installation.extracted() {
            return Ok(false);
        }
        match installation.pending_forward(updater) {
            Ok(Some(installed)) => {
                self.publish(
                    generation,
                    UpdateState::Ready {
                        version: installed.marker.version,
                    },
                );
                return Ok(true);
            }
            Err(error) if temporary_stage_error(&error) => return Err(error),
            _ => {}
        }
        if staging_accessible(installation)?
            && let Some(staged) = usable_stage(updater.deferred_install())?
            && usable_stage(updater.verified_staged(&staged.version))?
        {
            self.publish(
                generation,
                UpdateState::Ready {
                    version: staged.version,
                },
            );
            return Ok(true);
        }
        Ok(false)
    }

    /// Publishes `result` for `generation` and returns the new `etag`, retaining
    /// `previous` for an unchanged feed. Uses `installation` and `updater` to stage a release.
    ///
    /// # Errors
    ///
    /// Returns any failure that prevents staging an available release.
    fn checked(
        &self,
        generation: u64,
        installation: &launch::Installation,
        updater: &Updater,
        result: CheckOutcome,
        previous: UpdateState,
        etag: Option<String>,
    ) -> Result<Option<String>, UpdateError> {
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
                self.stage_available(generation, installation, updater, available, &previous)
            }
        }
    }

    /// Stages `available` for `generation` or retains a verified copy.
    /// Uses `installation` to build blocked states and `previous` to recognize
    /// a ready offer for the staged version. Returns the release `ETag` if applied.
    ///
    /// # Errors
    ///
    /// Returns a staging read or download failure from `updater`.
    fn stage_available(
        &self,
        generation: u64,
        installation: &launch::Installation,
        updater: &Updater,
        available: Available,
        previous: &UpdateState,
    ) -> Result<Option<String>, UpdateError> {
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
        if let Some(blocked) = stage_block(installation, updater)? {
            self.publish(generation, installation.blocked(blocked, version));
            return Ok(None);
        }
        if updater.was_rolled_back(&version)? {
            self.publish(generation, UpdateState::RolledBack { version });
            return Ok(available.etag);
        }
        let already_verified = matches!(previous, UpdateState::Ready { version: ready } if ready == &version)
            && updater
                .staged()?
                .is_some_and(|staged| staged.version == version);
        if !already_verified && !usable_stage(updater.verified_staged(&version))? {
            let download = updater.download(&available, &mut |step| {
                if self.download_step(generation, step) {
                    ControlFlow::Continue(())
                } else {
                    ControlFlow::Break(())
                }
            });
            if matches!(&download, Err(UpdateError::Io(error))
                if error.kind() == std::io::ErrorKind::PermissionDenied)
            {
                self.publish(
                    generation,
                    installation.blocked(UpdateBlocked::NotWritable, version),
                );
                return Ok(None);
            }
            download?;
        }
        self.publish(generation, UpdateState::Ready { version });
        Ok(available.etag)
    }

    /// Reports progress and lets a disabled or stopped worker cancel the download.
    pub(super) fn download_step(&self, generation: u64, step: Step) -> bool {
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
}

/// Recovers a verified offer hidden by `previous` after an idle or failed check.
/// Returns `previous` when there is no offer to recover.
/// Uses `installation` to check staging access, and `updater` to read and verify the offer.
///
/// # Errors
///
/// Returns local staging access and verification errors.
fn restore_ready_offer(
    installation: &launch::Installation,
    updater: &Updater,
    previous: UpdateState,
) -> Result<UpdateState, UpdateError> {
    if matches!(previous, UpdateState::Idle | UpdateState::Failed { .. })
        && !installation.extracted()
        && staging_accessible(installation)?
        && let Some(staged) = usable_stage(updater.staged())?
        && usable_stage(updater.verified_staged(&staged.version))?
    {
        return Ok(UpdateState::Ready {
            version: staged.version,
        });
    }
    Ok(previous)
}

/// Whether `installation` has staging that the updater can write to.
///
/// # Errors
///
/// Returns errors that do not establish an access or trust refusal.
fn staging_accessible(installation: &launch::Installation) -> Result<bool, UpdateError> {
    match installation.staging_writable() {
        Err(error) if staging_refusal(&error) => Ok(false),
        result => Ok(result?),
    }
}

/// Whether `error` carries a transient local I/O failure that can clear on retry.
/// Security.framework encodes Unix errors as 100,000 plus the errno.
pub(super) fn temporary_stage_error(error: &UpdateError) -> bool {
    use rustix::io::Errno;

    let code = match error {
        #[cfg(target_os = "macos")]
        UpdateError::Mac(crate::mac::MacError::Rejected(error)) => {
            error.code().checked_sub(100_000)
        }
        _ => io_cause(error).and_then(|error| {
            error
                .get_ref()
                .and_then(|source| source.downcast_ref::<crate::inspect::CheckSetup>())
                .map_or(error, |setup| &setup.0)
                .raw_os_error()
        }),
    };
    [
        Errno::MFILE,
        Errno::NFILE,
        Errno::AGAIN,
        Errno::INTR,
        Errno::NOMEM,
    ]
    .into_iter()
    .any(|errno| code == Some(errno.raw_os_error()))
}

/// Returns the underlying I/O error when `error` wraps a local stage or install failure.
pub(super) fn io_cause(error: &UpdateError) -> Option<&std::io::Error> {
    match error {
        UpdateError::Io(error)
        | UpdateError::Verify(crate::verify::VerifyError::Io(error))
        | UpdateError::SelfCheck(error)
        | UpdateError::InstalledSelfCheck(error)
        | UpdateError::Swap(crate::swap::SwapError::Aside { source: error, .. }) => Some(error),
        #[cfg(target_os = "macos")]
        UpdateError::Mac(crate::mac::MacError::Io(error)) => Some(error),
        _ => None,
    }
}

/// Returns `result`, using the empty value for an unusable staged copy.
///
/// # Errors
///
/// Returns transient failures so the next check can retry the same copy.
pub(super) fn usable_stage<T: Default>(result: Result<T, UpdateError>) -> Result<T, UpdateError> {
    match result {
        Err(error) if !temporary_stage_error(&error) => Ok(T::default()),
        result => result,
    }
}

/// Checks where `updater` can stage for `installation`. Returns a block
/// reason for an access or trust refusal and preserves other I/O failures.
fn stage_block(
    installation: &launch::Installation,
    updater: &Updater,
) -> Result<Option<UpdateBlocked>, UpdateError> {
    if installation.extracted() {
        return Ok(Some(UpdateBlocked::ExtractedAppImage));
    }
    match updater.preflight() {
        Ok(()) => {}
        Err(UpdateError::Blocked(reason)) => return Ok(Some(blocked_reason(&reason))),
        Err(error) => return Err(error),
    }
    match installation.staging_writable() {
        Ok(_) => Ok(None),
        Err(error) if staging_refusal(&error) => Ok(Some(UpdateBlocked::NotWritable)),
        Err(error) => Err(error.into()),
    }
}
