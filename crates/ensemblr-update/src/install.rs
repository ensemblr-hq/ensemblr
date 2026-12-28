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
        lock: &LockGuard,
    ) -> Result<Self, UpdateError> {
        if !marker.has_copy_evidence()
            || lock.marker()?.is_some()
            || marker
                .old_stamp
                .as_ref()
                .is_some_and(|stamp| !stamp.matches_before_exchange(layout.install_path()))
            || marker
                .new_stamp
                .as_ref()
                .is_some_and(|stamp| !stamp.matches_before_exchange(&marker.incoming))
        {
            return Err(UpdateError::RunningCopyChanged);
        }
        lock.arm(&marker)?;
        let installed = Self {
            layout: layout.clone(),
            marker,
        };
        if let Err(error) = installed.exchange(lock) {
            if !error.after_exchange() {
                lock.clear()?;
            }
            return Err(error);
        }
        installed.verify_exchanged()?;
        Ok(installed)
    }

    /// Whether this transaction's candidate is still installed, or why its stamp cannot be read.
    pub(crate) fn matches_candidate(&self) -> io::Result<bool> {
        self.marker.is_new_copy(self.layout.install_path())
    }

    /// Whether `path` holds this transaction's original copy, or why its stamp cannot be read.
    pub(crate) fn matches_backup(&self, path: &Path) -> io::Result<bool> {
        if Some(marker::identity(path)?.1) != self.marker.old_ino {
            return Ok(false);
        }
        self.marker
            .old_stamp
            .as_ref()
            .map_or(Ok(true), |stamp| stamp.matches_after_exchange(path))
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

    /// Checks the marker under `lock` and verifies the installed candidate's identity.
    /// A failed identity read is returned as an I/O error.
    pub(crate) fn recheck(&self, lock: &LockGuard) -> Result<(), UpdateError> {
        if !lock.directory.still_at(self.layout.staging())?
            || lock.marker()?.as_ref() != Some(&self.marker)
            || !self.matches_candidate()?
        {
            return Err(UpdateError::InstallSuperseded);
        }
        Ok(())
    }

    /// Checks the displaced copy against the trusted stamp, digest or signature and its version.
    pub(crate) fn verify_backup(
        &self,
        lock: &LockGuard,
        inspect: impl FnOnce(&Path) -> io::Result<crate::inspect::CopyReport>,
    ) -> Result<crate::inspect::CopyStamp, UpdateError> {
        self.recheck(lock)?;
        let path = &self.marker.incoming;
        let relative = path
            .strip_prefix(std::path::absolute(self.layout.staging())?)
            .map_err(io::Error::other)?;
        let directory = lock
            .directory
            .child(relative.parent().ok_or(UpdateError::BadInstallPath)?, false)?;
        let stamp = self
            .marker
            .old_stamp
            .as_ref()
            .ok_or(UpdateError::InstallSuperseded)?;
        if !self.matches_backup(path)? {
            return Err(UpdateError::InstallSuperseded);
        }
        let current = stamp.read_again(path)?;
        self.verify_backup_contents(path, relative, &directory)?;
        let report = inspect(path).map_err(crate::inspect::backup_check_error)?;
        if report.version.to_string() != self.marker.old_version {
            return Err(UpdateError::InstalledSelfCheck(io::Error::other(
                "backup reported a different version",
            )));
        }
        if stamp.read_again(path)? != current {
            return Err(UpdateError::InstallSuperseded);
        }
        Ok(current)
    }

    /// Verifies the backup at `path` by signature or by hashing its `relative`
    /// entry through its verified parent `directory`.
    ///
    /// # Errors
    ///
    /// Returns an error when the backup cannot be read or fails verification.
    fn verify_backup_contents(
        &self,
        path: &Path,
        relative: &Path,
        directory: &crate::layout::PrivateDir,
    ) -> Result<(), UpdateError> {
        if let Some(digest) = self.marker.backup_digest {
            let leaf = relative.file_name().ok_or(UpdateError::BadInstallPath)?;
            let mut file = directory.copy_file(leaf, crate::download::MAX_ARTIFACT_BYTES)?;
            if crate::inspect::appimage_hash(&mut file)? != digest {
                return Err(UpdateError::InstallSuperseded);
            }
        } else {
            Self::verify_requirement(path, self.marker.backup_requirement.as_deref())?;
        }
        Ok(())
    }

    /// Checks a signed bundle at `path` against the requirement recorded at install.
    fn verify_requirement(path: &Path, requirement: Option<&str>) -> Result<(), UpdateError> {
        #[cfg(target_os = "macos")]
        if let Some(requirement) = requirement {
            crate::mac::check_requirement(path, requirement)?;
            return Ok(());
        }
        let _ = (path, requirement);
        Err(UpdateError::InstallSuperseded)
    }

    /// Fails unless the copy at `path` is the recorded one: an AppImage by
    /// the `digest` of its contents, a bundle, which has none, by the
    /// requirement recorded for the backup.
    ///
    /// # Errors
    ///
    /// The copy can't be read or fails the check.
    fn verify_contents_at(&self, path: &Path, digest: Option<[u8; 32]>) -> Result<(), UpdateError> {
        if let Some(digest) = digest {
            if crate::inspect::appimage_hash(&mut crate::inspect::open_image(path)?)? != digest {
                return Err(UpdateError::InstallSuperseded);
            }
        } else {
            Self::verify_requirement(path, self.marker.backup_requirement.as_deref())?;
        }
        Ok(())
    }

    /// Verifies the installed candidate's identity and contents before any exec or rollback.
    /// Returns its fresh stamp or an error if verification fails.
    pub(crate) fn verify_installed(&self) -> Result<crate::inspect::CopyStamp, UpdateError> {
        let path = self.layout.install_path();
        let stamp = self
            .marker
            .new_stamp
            .as_ref()
            .ok_or(UpdateError::InstallSuperseded)?;
        if !self.matches_candidate()? {
            return Err(UpdateError::InstallSuperseded);
        }
        let current = stamp.read_again(path)?;
        self.verify_contents_at(path, self.marker.candidate_digest)?;
        if stamp.read_again(path)? != current {
            return Err(UpdateError::InstallSuperseded);
        }
        Ok(current)
    }

    /// Verifies the original before resuming a forward exchange, returning any read or verification error.
    pub(crate) fn verify_original_at_install_path(&self) -> Result<(), UpdateError> {
        let path = self.layout.install_path();
        if !self.matches_backup(path)? {
            return Err(UpdateError::InstallSuperseded);
        }
        self.verify_contents_at(path, self.marker.backup_digest)
    }

    /// Returns whether rollback `error` occurred after exchange and the original
    /// now verifies at the install path, allowing relaunch before settlement.
    #[cfg(feature = "daemon")]
    pub(crate) fn can_relaunch_after(&self, error: &UpdateError) -> bool {
        error.after_exchange() && self.verify_original_at_install_path().is_ok()
    }

    /// Rolls back while holding the instance and install locks. A successful
    /// exchange with an I/O failure leaves the marker for startup recovery.
    /// `backup` must have passed `verify_backup` under `lock`. The candidate
    /// needs only its recorded identity: it is displaced, never executed.
    pub(crate) fn rollback(
        &self,
        lock: &LockGuard,
        backup: &crate::inspect::CopyStamp,
    ) -> Result<(), UpdateError> {
        self.recheck(lock)?;
        let candidate = self
            .marker
            .new_stamp
            .as_ref()
            .ok_or(UpdateError::InstallSuperseded)?
            .read_again(self.layout.install_path())?;
        if !self.marker.rollback
            || !backup.matches_before_exchange(&self.marker.incoming)
            || !candidate.matches_before_exchange(self.layout.install_path())
        {
            return Err(UpdateError::InstallSuperseded);
        }
        let rolling_back = Marker {
            rolling_back: true,
            ..self.marker.clone()
        };
        lock.arm(&rolling_back)?;
        self.exchange(lock)?;
        (|| {
            if !backup.matches_after_exchange(self.layout.install_path())? {
                return Err(UpdateError::InstallSuperseded);
            }
            transaction::record_rolled_back(lock, &self.marker)?;
            lock.clear()?;
            Ok(())
        })()
        .map_err(|error| UpdateError::AfterExchange(Box::new(error)))
    }

    /// Exchanges the installed name and staged name through their directory handles.
    pub(crate) fn exchange(&self, lock: &LockGuard) -> Result<(), UpdateError> {
        self.exchange_with_sync(lock, std::convert::identity)
    }

    /// Swaps a verified forward install under `lock`, recording a live request's
    /// `reopen` choice first. A startup recovery uses the original choice.
    #[cfg(any(feature = "daemon", test))]
    pub(crate) fn finish_forward(
        &self,
        lock: &LockGuard,
        reopen: Option<marker::Reopen>,
    ) -> Result<(), UpdateError> {
        if let Some(reopen) = reopen.filter(|reopen| {
            reopen.requested != self.marker.reopen || reopen.desktop != self.marker.desktop
        }) {
            let mut marker = self.marker.clone();
            marker.reopen = reopen.requested;
            marker.desktop = reopen.desktop;
            lock.arm(&marker)?;
        }
        self.exchange(lock)?;
        self.verify_exchanged()
    }

    /// Verifies the new copy once it's installed. Any failure says that the
    /// exchange has already happened.
    fn verify_exchanged(&self) -> Result<(), UpdateError> {
        self.verify_installed()
            .map(|_| ())
            .map_err(|error| UpdateError::AfterExchange(Box::new(error)))
    }

    /// Exchanges under `lock` and passes each directory sync through `check_sync`.
    /// Returns a durability error if either directory's sync fails.
    pub(crate) fn exchange_with_sync(
        &self,
        lock: &LockGuard,
        mut check_sync: impl FnMut(io::Result<()>) -> io::Result<()>,
    ) -> Result<(), UpdateError> {
        if !lock.directory.still_at(self.layout.staging())? {
            return Err(UpdateError::InstallSuperseded);
        }
        let relative = self
            .marker
            .incoming
            .strip_prefix(std::path::absolute(self.layout.staging())?)
            .map_err(io::Error::other)?;
        let staged = lock
            .directory
            .child(relative.parent().ok_or(UpdateError::BadInstallPath)?, false)?;
        let installed = self.layout.install_path();
        let installed_parent = installed.parent().ok_or(UpdateError::BadInstallPath)?;
        let staged_parent = self
            .marker
            .incoming
            .parent()
            .ok_or(UpdateError::BadInstallPath)?;
        let install_parent = std::fs::File::open(installed_parent)?;
        let first = relative.file_name().ok_or(UpdateError::BadInstallPath)?;
        let second = installed.file_name().ok_or(UpdateError::BadInstallPath)?;
        if let Err(error) = staged.relocate(
            first,
            &install_parent,
            second,
            rustix::fs::RenameFlags::EXCHANGE,
        ) {
            return Err(swap::exchange_error(&self.marker.incoming, error).into());
        }
        swap::sync_pair([
            (staged_parent, check_sync(staged.sync())),
            (installed_parent, check_sync(install_parent.sync_all())),
        ])
        .map_err(|error| UpdateError::AfterExchange(Box::new(error.into())))
    }

    /// Removes the displaced copy under `lock` when staging is trusted and its identity matches.
    /// A missing backup needs no cleanup. Other read or removal failures are returned.
    pub(crate) fn remove_backup(&self, lock: &LockGuard) -> Result<(), UpdateError> {
        if !lock.directory.still_at(self.layout.staging())? {
            return Ok(());
        }
        match self.matches_backup(&self.marker.incoming) {
            Ok(true) => {}
            Ok(false) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        }
        let path = self
            .marker
            .incoming
            .strip_prefix(std::path::absolute(self.layout.staging())?)
            .map_err(io::Error::other)?;
        let parent = lock
            .directory
            .child(path.parent().ok_or(UpdateError::BadInstallPath)?, false)?;
        parent.remove_copy(
            path.file_name().ok_or(UpdateError::BadInstallPath)?,
            crate::download::MAX_ARTIFACT_BYTES,
        )?;
        Ok(())
    }

    /// Returns the marker belonging to `owner` from a staging folder already locked.
    pub(crate) fn owned(
        layout: Layout,
        owner: &Owner,
        lock: &LockGuard,
    ) -> io::Result<Option<Self>> {
        let Some(marker) = lock
            .marker()?
            .filter(|marker| marker.owner.as_ref() == Some(owner))
        else {
            return Ok(None);
        };
        if !marker.has_copy_evidence() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "incomplete update marker",
            ));
        }
        Ok(Some(Self { layout, marker }))
    }
}
