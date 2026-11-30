//! The two halves of an install: [`PendingInstall`], armed but not swapped,
//! and [`Installed`], swapped and waiting for the new daemon.

use std::ffi::OsString;
use std::fs::TryLockError;
use std::io;
use std::time::Duration;

use crate::error::UpdateError;
use crate::layout::Layout;
use crate::marker::{self, Marker};
use crate::swap::{self, SwapError};
use crate::transaction::{self, Outcome};
use crate::watchdog::{self, Clock, WallClock, WatchdogArgs};

/// How long commit waits for the watchdog to open the marker.
const ACK_TIMEOUT: Duration = Duration::from_secs(10);

/// An install that is armed: the marker is written, and nothing is swapped.
///
/// Start the watchdog from [`PendingInstall::watchdog_args`] first, so that a
/// swap is never in flight without one, then [`PendingInstall::commit`]. When
/// the watchdog won't start, [`PendingInstall::abort`].
#[derive(Debug)]
pub struct PendingInstall {
    layout: Layout,
    marker: Marker,
    watchdog: WatchdogArgs,
    deferred: Option<Vec<u8>>,
}

/// A swap that has happened. The new copy is at the install path and the old
/// one in the backup, until the new daemon confirms or the watchdog rolls
/// back.
#[derive(Debug)]
pub struct Installed {
    layout: Layout,
    marker: Marker,
    restart: Vec<OsString>,
}

impl PendingInstall {
    /// A pending install with its marker armed.
    pub(crate) fn new(
        layout: Layout,
        marker: Marker,
        watchdog: WatchdogArgs,
        deferred: Option<Vec<u8>>,
    ) -> Self {
        Self {
            layout,
            marker,
            watchdog,
            deferred,
        }
    }

    /// What to pass [`watchdog::spawn`].
    #[must_use]
    pub fn watchdog_args(&self) -> &WatchdogArgs {
        &self.watchdog
    }

    /// Waits up to 10 seconds for this transaction's watchdog to open the
    /// marker, then atomically swaps in the verified staged copy. On success,
    /// the caller exits so its supervisor can start the new daemon.
    ///
    /// # Errors
    ///
    /// The watchdog failed to acknowledge, the candidate changed, the marker
    /// was settled, or the swap failed. A possibly completed exchange keeps
    /// its marker so the watchdog or startup can settle it.
    pub fn commit(self) -> Result<Installed, UpdateError> {
        self.commit_when(&WallClock::new(), ACK_TIMEOUT, || true)
    }

    /// Commits only if `permit_swap` still allows replacing the installed copy.
    #[cfg(feature = "daemon")]
    pub(crate) fn commit_if(
        self,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<Installed, UpdateError> {
        self.commit_when(&WallClock::new(), ACK_TIMEOUT, permit_swap)
    }

    /// Waits for readiness with a test clock, then commits.
    #[cfg(test)]
    pub(crate) fn commit_with(
        self,
        clock: &dyn Clock,
        timeout: Duration,
    ) -> Result<Installed, UpdateError> {
        self.commit_when(clock, timeout, || true)
    }

    /// Waits for the live watchdog, then checks the swap permit at the replacement boundary.
    fn commit_when(
        self,
        clock: &dyn Clock,
        timeout: Duration,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<Installed, UpdateError> {
        loop {
            let lock = match self.layout.try_lock() {
                Ok(lock) => lock,
                Err(TryLockError::WouldBlock) if clock.elapsed() < timeout => {
                    clock.wait();
                    continue;
                }
                Err(TryLockError::WouldBlock) => return Err(UpdateError::WatchdogNotReady),
                Err(TryLockError::Error(error)) => return Err(error.into()),
            };
            if marker::read(&self.layout.marker())?
                .is_none_or(|current| current.id != self.marker.id)
            {
                return Err(UpdateError::InstallSuperseded);
            }
            if watchdog::acknowledged(&self.layout, &self.marker.id)? {
                return self.swap(permit_swap);
            }
            if clock.elapsed() >= timeout {
                marker::clear(&self.layout.marker())?;
                return Err(UpdateError::WatchdogNotReady);
            }
            drop(lock);
            clock.wait();
        }
    }

    /// Swaps the reserved candidate into place while the caller holds the lock.
    fn swap(self, permit_swap: impl FnOnce() -> bool) -> Result<Installed, UpdateError> {
        if !self.marker.candidate_unchanged().unwrap_or(false) {
            marker::clear(&self.layout.marker())?;
            return Err(UpdateError::NothingStaged);
        }
        if Some(marker::inode(self.layout.install_path())?) != self.marker.old_ino {
            marker::clear(&self.layout.marker())?;
            return Err(UpdateError::InstallSuperseded);
        }
        if !permit_swap() {
            if let Some(deferred) = &self.deferred {
                marker::write_atomic(&self.layout.deferred_file(), deferred)?;
            }
            marker::clear(&self.layout.marker())?;
            return Err(UpdateError::Cancelled);
        }
        match swap::replace(
            self.layout.install_path(),
            &self.marker.incoming,
            &self.layout.backup(),
        ) {
            Ok(()) => {}
            Err(error @ (SwapError::Stranded { .. } | SwapError::Durability { .. })) => {
                return Err(error.into());
            }
            Err(error) => {
                marker::clear(&self.layout.marker())?;
                return Err(error.into());
            }
        }
        let _ = swap::remove_any(&self.layout.staged_file());
        Ok(Installed {
            layout: self.layout,
            marker: self.marker,
            restart: self.watchdog.restart,
        })
    }

    /// Gives the install up before the swap: clears the marker, which the
    /// watchdog, if one is running, reads as the end of the install.
    ///
    /// # Errors
    ///
    /// The file system's error when the lock or the marker can't be used.
    pub fn abort(self) -> io::Result<()> {
        let _lock = self.layout.lock()?;
        match marker::read(&self.layout.marker())? {
            Some(current) if current.id == self.marker.id => marker::clear(&self.layout.marker()),
            _ => Ok(()),
        }
    }
}

impl Installed {
    /// Where the old copy is.
    #[must_use]
    pub fn backup(&self) -> std::path::PathBuf {
        self.layout.backup()
    }

    /// Undoes the swap now, for a caller that can't wait for the watchdog:
    /// puts the old copy back, records the version as rolled back and runs
    /// the restart command. [`Outcome::Superseded`] when the marker isn't this
    /// install's any more, because the watchdog or the new daemon settled it
    /// first.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Swap`] when the old copy can't be put back, and
    /// [`UpdateError::Io`] when the lock or the marker can't be used.
    pub fn roll_back(&self) -> Result<Outcome, UpdateError> {
        let outcome = self.undo_swap()?;
        Ok(watchdog::restarted(outcome, &self.restart))
    }

    /// Restores the running daemon's old installation without relaunching it.
    pub(crate) fn undo_swap(&self) -> Result<Outcome, UpdateError> {
        let lock = self.layout.lock()?;
        match marker::read(&self.layout.marker())? {
            Some(current) if current.id == self.marker.id => {
                transaction::settle(&self.layout, &current, &lock)
            }
            _ => Ok(Outcome::Superseded),
        }
    }
}
