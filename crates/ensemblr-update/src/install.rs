//! The daemon's on-disk update transaction. The marker is durable before the
//! atomic exchange. After the exchange the old copy is at the staged path,
//! so a crash cannot strand the installation between a swap and a rename.

use std::io;
use std::path::Path;

use crate::error::UpdateError;
use crate::layout::{Layout, LockGuard};
use crate::marker::{self, Marker, Owner};
use crate::swap;
use crate::transaction;

#[derive(Debug, Clone)]
pub(crate) struct Installed {
    pub(crate) layout: Layout,
    pub(crate) marker: Marker,
}

impl Installed {
    /// Exchanges the verified candidate with the original named by `marker`.
    /// The caller holds the instance locks and `lock` until the swap finishes.
    pub(crate) fn swap(
        layout: &Layout,
        marker: Marker,
        _lock: &LockGuard,
    ) -> Result<Self, UpdateError> {
        marker::arm(&layout.marker(), &marker)?;
        if marker
            .old_stamp
            .as_ref()
            .is_some_and(|stamp| !stamp.matches_before_exchange(layout.install_path()))
            || marker
                .new_stamp
                .as_ref()
                .is_some_and(|stamp| !stamp.matches_before_exchange(&marker.incoming))
        {
            marker::clear(&layout.marker())?;
            return Err(UpdateError::RunningCopyChanged);
        }
        if let Err(error) = swap::exchange_installed(layout.install_path(), &marker.incoming) {
            if !matches!(error, swap::SwapError::Durability { .. }) {
                marker::clear(&layout.marker())?;
            }
            return Err(error.into());
        }
        Ok(Self {
            layout: layout.clone(),
            marker,
        })
    }

    /// Whether this transaction's candidate is still installed.
    pub(crate) fn matches_candidate(&self) -> bool {
        self.marker.is_new_copy(self.layout.install_path())
    }

    /// Checks that `path` holds this transaction's original copy.
    pub(crate) fn matches_backup(&self, path: &Path) -> bool {
        marker::identity(path).is_ok_and(|(device, inode)| {
            Some(device) == self.marker.old_dev && Some(inode) == self.marker.old_ino
        }) && self
            .marker
            .old_stamp
            .as_ref()
            .is_none_or(|stamp| stamp.matches_after_exchange(path))
    }

    /// Syncs the install and staged names recovered from a previous exchange.
    pub(crate) fn sync_copies(&self) -> Result<(), UpdateError> {
        let staged = self
            .marker
            .incoming
            .parent()
            .filter(|path| path.exists())
            .map_or_else(|| self.layout.marker(), |_| self.marker.incoming.clone());
        swap::sync_exchange(self.layout.install_path(), &staged)?;
        Ok(())
    }

    /// Rechecks the complete marker under `lock` and requires the installed candidate.
    pub(crate) fn recheck(&self, _lock: &LockGuard) -> Result<(), UpdateError> {
        if marker::read(&self.layout.marker())?.as_ref() != Some(&self.marker)
            || !self.matches_candidate()
        {
            return Err(UpdateError::InstallSuperseded);
        }
        Ok(())
    }

    /// Rolls back while holding the instance and install locks. A successful
    /// exchange with an I/O failure leaves the marker for startup recovery.
    pub(crate) fn rollback(&self, lock: &LockGuard) -> Result<(), UpdateError> {
        self.recheck(lock)?;
        if !self.marker.rollback || !self.matches_backup(&self.marker.incoming) {
            return Err(UpdateError::InstallSuperseded);
        }
        let rolling_back = Marker {
            rolling_back: true,
            ..self.marker.clone()
        };
        marker::arm(&self.layout.marker(), &rolling_back)?;
        swap::exchange_installed(self.layout.install_path(), &self.marker.incoming)?;
        transaction::record_rolled_back(&self.layout, &self.marker)?;
        marker::clear(&self.layout.marker())?;
        Ok(())
    }

    /// Returns the marker belonging to `owner` from a staging folder already locked.
    pub(crate) fn owned(
        layout: Layout,
        owner: &Owner,
        _lock: &LockGuard,
    ) -> io::Result<Option<Self>> {
        Ok(marker::read(&layout.marker())?
            .filter(|marker| marker.owner.as_ref() == Some(owner))
            .map(|marker| Self { layout, marker }))
    }
}
