//! The two halves of an install: [`PendingInstall`], armed but not swapped,
//! and [`Installed`], swapped and waiting for the new daemon.

use crate::error::UpdateError;
use crate::layout::Layout;
use crate::marker::{self, Marker};
use crate::swap::{self, SwapError};
use crate::transaction::{self, Outcome};
use crate::watchdog::{self, WatchdogArgs};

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
}

/// A swap that has happened. The new copy is at the install path and the old
/// one in the backup, until the new daemon confirms or the watchdog rolls
/// back.
#[derive(Debug)]
pub struct Installed {
    layout: Layout,
    marker: Marker,
    restart: Vec<String>,
}

impl PendingInstall {
    /// A pending install with its marker armed.
    pub(crate) fn new(layout: Layout, marker: Marker, watchdog: WatchdogArgs) -> Self {
        Self {
            layout,
            marker,
            watchdog,
        }
    }

    /// What to pass [`watchdog::spawn`].
    #[must_use]
    pub fn watchdog_args(&self) -> &WatchdogArgs {
        &self.watchdog
    }

    /// Swaps the staged copy in, atomically where the file system can, and
    /// keeps the old copy in the backup. Everything happens under the staging
    /// folder's lock. Then the caller exits and lets its supervisor start the
    /// new daemon.
    ///
    /// # Errors
    ///
    /// [`UpdateError::InstallSuperseded`] when the marker isn't this
    /// install's any more, so nothing is swapped, and [`UpdateError::Swap`]
    /// otherwise: the old copy is at the install path and the marker cleared,
    /// except for [`SwapError::Stranded`], which keeps the marker so that the
    /// watchdog settles it.
    pub fn commit(self) -> Result<Installed, UpdateError> {
        let _lock = self.layout.lock()?;
        match marker::read(&self.layout.marker())? {
            Some(current) if current.id == self.marker.id => {}
            _ => return Err(UpdateError::InstallSuperseded),
        }
        match swap::replace(
            self.layout.install_path(),
            &self.marker.incoming,
            &self.layout.backup(),
        ) {
            Ok(()) => {}
            Err(error @ SwapError::Stranded { .. }) => return Err(error.into()),
            Err(error) => {
                marker::clear(&self.layout.marker())?;
                return Err(error.into());
            }
        }
        let _ = std::fs::remove_file(self.layout.staged_file());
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
    pub fn abort(self) -> std::io::Result<()> {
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
        let outcome = {
            let lock = self.layout.lock()?;
            match marker::read(&self.layout.marker())? {
                Some(current) if current.id == self.marker.id => {
                    transaction::settle(&self.layout, &current, &lock)?
                }
                _ => Outcome::Superseded,
            }
        };
        Ok(watchdog::restarted(outcome, &self.restart))
    }
}
