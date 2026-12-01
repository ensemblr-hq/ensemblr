//! The updater a daemon runs: check, download and verify, install. Each step
//! blocks, so a daemon calls it from a thread of its own.
//!
use std::{fs, io};

use crate::config::{CheckOutcome, Config, Staged};
use crate::error::UpdateError;
use crate::feed::{FeedDocument, FeedError};
use crate::fetch::{Client, Conditional, FetchError, MAX_FEED_BYTES};
#[cfg(any(feature = "daemon", test))]
use crate::install::Installed;
use crate::layout::{Layout, LockGuard};
use crate::marker::{self, Marker};
use crate::preflight;
use crate::transaction;
use crate::{release, swap, version};

mod stage;
#[cfg(test)]
mod tests;

/// Runs one app's updates.
#[derive(Debug)]
pub struct Updater {
    config: Config,
    current: semver::Version,
    client: Client,
    pub(crate) layout: Layout,
}

impl Updater {
    /// An updater for the app `config` describes.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Version`] when the running version isn't strict semver,
    /// and [`UpdateError::BadInstallPath`] when the install path has no file
    /// name.
    pub fn new(config: Config) -> Result<Self, UpdateError> {
        let config = Config {
            install_path: resolve_install_path(&config.install_path)?,
            ..config
        };
        let current = version::parse(&config.current_version)?;
        let client = Client::new(&config.source);
        let layout = Layout::new(&config.staging_dir, &config.install_path)
            .ok_or(UpdateError::BadInstallPath)?;
        Ok(Self {
            config,
            current,
            client,
            layout,
        })
    }

    /// Whether this copy can be replaced at all, staging where the config
    /// says. Ask before downloading anything: a [`crate::Blocked`] copy gets a
    /// message and a link, never an update.
    ///
    /// # Errors
    ///
    /// A [`crate::Blocked`] reason or a local I/O error.
    pub fn preflight(&self) -> Result<(), UpdateError> {
        preflight::check(&self.config.install_path, &self.config.staging_dir)
    }

    /// Asks GitHub for the newest published release and, when it is newer
    /// than the running version, reads and checks its feed document. `etag` is
    /// the list's `ETag` from an earlier check.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Fetch`] when GitHub can't be reached, a rate limit
    /// being [`FetchError::RateLimited`], and the release or feed error when
    /// what it says is unusable: a missing document is
    /// [`FeedError::Missing`].
    pub fn check(&self, etag: Option<&str>) -> Result<CheckOutcome, UpdateError> {
        match self.check_feed(etag)? {
            CheckOutcome::Available(available)
                if self.was_rolled_back(&available.version.to_string())? =>
            {
                Ok(CheckOutcome::RolledBack {
                    version: available.version,
                    etag: available.etag,
                })
            }
            result => Ok(result),
        }
    }

    /// Checks the feed without touching staging or rollback history.
    pub(crate) fn check_feed(&self, etag: Option<&str>) -> Result<CheckOutcome, UpdateError> {
        let (body, etag) = match self.client.releases(&self.config.source, etag)? {
            Conditional::NotModified => return Ok(CheckOutcome::NotModified),
            Conditional::Fresh { body, etag } => (body, etag),
        };
        let release = release::pick(&body)?;
        if !version::is_newer(&release.version, &self.current) {
            return Ok(CheckOutcome::UpToDate { etag });
        }
        let feed = self.read_feed(&release)?;
        let version = version::parse(&feed.name)?;
        if !version::is_newer(&version, &self.current) {
            return Ok(CheckOutcome::UpToDate { etag });
        }
        Ok(CheckOutcome::Available(crate::config::Available {
            version,
            feed,
            etag,
        }))
    }

    /// Checks local history for a failed installation of `version`.
    pub(crate) fn was_rolled_back(&self, version: &str) -> io::Result<bool> {
        transaction::was_rolled_back(&self.layout, version)
    }

    /// The update a previous run staged and that still applies: it is where
    /// this version's update is staged, not a symlink, and newer than the
    /// running version. Anything else in the staging folder is discarded.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Io`] when the staging folder can't be read.
    pub fn staged(&self) -> Result<Option<Staged>, UpdateError> {
        let lock = self.layout.lock()?;
        let staged = self.read_staged(&lock)?;
        if staged.is_none() {
            self.discard_unreserved(&lock)?;
        }
        Ok(staged)
    }

    /// Reads the staging record under `lock` and checks that it still applies.
    ///
    /// # Errors
    ///
    /// The record or its artifact could not be checked.
    fn read_staged(&self, lock: &LockGuard) -> io::Result<Option<Staged>> {
        let bytes = match lock
            .directory
            .read("staged.json".as_ref(), crate::layout::STATE_LIMIT)
        {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let Ok(staged) = serde_json::from_slice::<Staged>(&bytes) else {
            return Ok(None);
        };
        Ok(self.applies(&staged)?.then_some(staged))
    }

    /// Records a request to install `staged` the next time the daemon starts.
    ///
    /// # Errors
    ///
    /// The staged update no longer verifies or the request could not be written.
    pub fn defer_install(&self, staged: &Staged) -> Result<(), UpdateError> {
        let lock = self.layout.lock()?;
        Self::require_unreserved(&lock)?;
        if self.read_staged(&lock)?.as_ref() != Some(staged) {
            return Err(UpdateError::NothingStaged);
        }
        self.verify_staged(staged)?;
        lock.directory.write(
            "install-at-startup".as_ref(),
            staged.version.as_bytes(),
            crate::layout::STATE_LIMIT,
        )?;
        Ok(())
    }

    /// Returns the requested staged update at daemon startup, if still valid
    /// and no install is already in flight. Run the install sequence before serving clients.
    ///
    /// # Errors
    ///
    /// The staging lock or request could not be read.
    pub fn deferred_install(&self) -> Result<Option<Staged>, UpdateError> {
        let lock = self.layout.lock()?;
        if lock.marker()?.is_some() {
            return Ok(None);
        }
        let requested = match lock
            .directory
            .read("install-at-startup".as_ref(), crate::layout::STATE_LIMIT)
        {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        Ok(self
            .read_staged(&lock)?
            .filter(|staged| staged.version.as_bytes() == requested))
    }

    /// Clears only the deferred request for `version` after a real install failure.
    #[cfg(feature = "daemon")]
    pub(crate) fn forget_deferred(&self, version: &str) -> Result<(), UpdateError> {
        let lock = self.layout.lock()?;
        if lock.marker()?.is_some() {
            return Ok(());
        }
        let name = "install-at-startup".as_ref();
        if lock
            .directory
            .read(name, crate::layout::STATE_LIMIT)
            .is_ok_and(|request| request == version.as_bytes())
        {
            lock.directory.remove(name, crate::layout::STATE_LIMIT)?;
        }
        Ok(())
    }
}

impl Updater {
    /// Inspects both copies under the install lock and exchanges a verified newer release.
    #[cfg(any(feature = "daemon", test))]
    pub(crate) fn install_for(
        &self,
        staged: &Staged,
        owner: marker::Owner,
        reopen: impl Into<marker::Reopen>,
        inspect: impl Fn(&std::path::Path) -> io::Result<crate::inspect::CopyReport>,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<Installed, UpdateError> {
        let lock = self.layout.lock()?;
        Self::require_unreserved(&lock)?;
        self.preflight()?;
        let mut record = self.verify_candidate(staged, &lock)?;
        let (old_stamp, old) = self.inspect_installed(&inspect)?;
        Self::require_newer(staged, &old.version)?;
        crate::inspect::preserve_access(
            self.layout.install_path(),
            &staged.path,
            old_stamp.is_bundle(),
        )
        .map_err(|error| {
            tracing::warn!(%error, "couldn't preserve access to the installed application");
            preflight::access_error(self.layout.install_path(), error)
        })?;
        let (new_stamp, new) = match self.inspect_candidate(staged, &inspect) {
            Ok(checked) => checked,
            Err(error) => {
                Self::record_bad_candidate(&lock, &record, &error)?;
                return Err(error);
            }
        };
        record.rollback = old.formats.is_some() && old.formats == new.formats;
        record.old_dev = Some(old_stamp.entry.0);
        record.old_ino = Some(old_stamp.entry.1);
        record.old_version = old.version.to_string();
        record.old_stamp = Some(old_stamp.clone());
        record.new_stamp = Some(new_stamp.clone());
        self.seal_backup(&mut record)?;
        record.owner = Some(owner);
        let reopen = reopen.into();
        record.reopen = reopen.requested;
        record.desktop = reopen.desktop;
        self.require_stamps(staged, &old_stamp, &new_stamp)?;
        if !permit_swap() {
            return Err(UpdateError::Cancelled);
        }
        Installed::swap(&self.layout, record, &lock)
    }

    /// Finishes `installed` after recovery of its original names, applying `live_reopen`
    /// if supplied. Uses `inspect` to self-check the copies before asking `permit_swap`.
    ///
    /// # Errors
    ///
    /// Reports `ForwardRetired` when it clears a transaction with a missing staged file,
    /// or returns a verification, cancellation, or file system error.
    #[cfg(any(feature = "daemon", test))]
    pub(crate) fn finish_install(
        &self,
        installed: &Installed,
        live_reopen: Option<marker::Reopen>,
        inspect: impl Fn(&std::path::Path) -> io::Result<crate::inspect::CopyReport>,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<(), UpdateError> {
        let lock = self.layout.lock()?;
        let record = &installed.marker;
        self.require_forward_exchange(installed, &lock)?;
        installed.verify_original_at_install_path()?;
        let (old_stamp, old) = self.inspect_installed(&inspect)?;
        if old.version.to_string() != record.old_version {
            return Err(UpdateError::InstallSuperseded);
        }
        let staged = Staged {
            version: record.version.clone(),
            path: record.incoming.clone(),
        };
        Self::require_newer(&staged, &old.version)?;
        if self.retire_missing_forward(&lock, record, &staged)? {
            return Err(UpdateError::ForwardRetired);
        }
        if !self.staged_location_matches(&staged)? || !record.is_new_copy(&staged.path)? {
            return Self::reject_forward(&lock, record, UpdateError::NothingStaged);
        }
        let new_stamp = match self.inspect_candidate(&staged, &inspect) {
            Ok((stamp, _)) => stamp,
            Err(error) => return Self::reject_forward(&lock, record, error),
        };
        self.require_stamps(&staged, &old_stamp, &new_stamp)?;
        if !permit_swap() {
            return Err(UpdateError::Cancelled);
        }
        installed.finish_forward(&lock, live_reopen)
    }

    /// Checks that `installed` still describes a forward exchange under `lock`.
    /// Reports a superseded install or preflight failure before either copy is inspected.
    #[cfg(any(feature = "daemon", test))]
    fn require_forward_exchange(
        &self,
        installed: &Installed,
        lock: &LockGuard,
    ) -> Result<(), UpdateError> {
        let record = &installed.marker;
        if record.rollback
            || lock.marker()?.as_ref() != Some(record)
            || !installed.matches_backup(self.layout.install_path())?
        {
            return Err(UpdateError::InstallSuperseded);
        }
        if let Err(error) = self.preflight() {
            return Self::reject_forward(lock, record, error);
        }
        Ok(())
    }

    /// Records the original installed file's digest or bundle requirement in `record`.
    #[cfg(any(feature = "daemon", test))]
    fn seal_backup(&self, record: &mut Marker) -> Result<(), UpdateError> {
        let path = self.layout.install_path();
        if self.config.target.platform() == crate::Platform::Linux {
            let mut file = crate::inspect::open_image(path)?;
            record.backup_digest = Some(crate::inspect::appimage_hash(&mut file)?);
            let from = self.layout.private_parent(&record.incoming, false)?;
            let leaf = record
                .incoming
                .file_name()
                .ok_or(UpdateError::BadInstallPath)?;
            let mut file = from.copy_file(leaf, crate::download::MAX_ARTIFACT_BYTES)?;
            record.candidate_digest = Some(crate::inspect::appimage_hash(&mut file)?);
        }
        #[cfg(target_os = "macos")]
        if self.config.target.platform() == crate::Platform::Darwin {
            let requirement = self
                .config
                .requirement
                .clone()
                .map_or_else(|| crate::mac::designated_requirement(path), Ok)?;
            crate::mac::check_requirement(path, &requirement)?;
            record.backup_requirement = Some(requirement);
        }
        Ok(())
    }

    /// Retires a bad `record` under `lock`. Local `error`s leave the marker in place.
    #[cfg(any(feature = "daemon", test))]
    fn reject_forward(
        lock: &LockGuard,
        record: &Marker,
        error: UpdateError,
    ) -> Result<(), UpdateError> {
        if Self::record_bad_candidate(lock, record, &error)?
            && let Err(clear) = lock.clear()
        {
            tracing::warn!(%clear, "couldn't clear the failed update marker");
        }
        Err(error)
    }

    /// Records a candidate's own `error` against `record` under `lock`.
    #[cfg(any(feature = "daemon", test))]
    fn record_bad_candidate(
        lock: &LockGuard,
        record: &Marker,
        error: &UpdateError,
    ) -> Result<bool, UpdateError> {
        use crate::verify::VerifyError;
        let bad = match error {
            UpdateError::SelfCheck(error) => {
                !crate::inspect::check_setup_failed(error)
                    && (crate::inspect::bad_executable(error)
                        || (error.raw_os_error().is_none()
                            && matches!(
                                error.kind(),
                                io::ErrorKind::Other
                                    | io::ErrorKind::InvalidData
                                    | io::ErrorKind::TimedOut
                            )))
            }
            UpdateError::Verify(
                VerifyError::SignatureMalformed(_)
                | VerifyError::Mismatch(_)
                | VerifyError::WrongFile { .. },
            ) => true,
            #[cfg(target_os = "macos")]
            UpdateError::Mac(error) => error.rejects_candidate(),
            _ => false,
        };
        if bad {
            transaction::record_rolled_back(lock, record)?;
        }
        Ok(bad)
    }

    /// Verifies and inspects the copy that will become the backup.
    #[cfg(any(feature = "daemon", test))]
    fn inspect_installed(
        &self,
        inspect: &impl Fn(&std::path::Path) -> io::Result<crate::inspect::CopyReport>,
    ) -> Result<(crate::inspect::CopyStamp, crate::inspect::CopyReport), UpdateError> {
        let path = self.layout.install_path();
        let stamp = self.copy_stamp(path).map_err(|error| match error {
            UpdateError::Io(error) => preflight::access_error(path, error),
            error => error,
        })?;
        #[cfg(target_os = "macos")]
        if self.config.target.platform() == crate::Platform::Darwin {
            let requirement = match &self.config.requirement {
                Some(requirement) => requirement.clone(),
                None => crate::mac::designated_requirement(path)?,
            };
            crate::mac::check_requirement(path, &requirement)?;
        }
        let report = inspect(path).map_err(UpdateError::InstalledSelfCheck)?;
        if self.copy_stamp(path)? != stamp {
            return Err(UpdateError::RunningCopyChanged);
        }
        Ok((stamp, report))
    }

    /// Re-verifies the staged signature immediately before running the self-check.
    #[cfg(any(feature = "daemon", test))]
    fn inspect_candidate(
        &self,
        staged: &Staged,
        inspect: &impl Fn(&std::path::Path) -> io::Result<crate::inspect::CopyReport>,
    ) -> Result<(crate::inspect::CopyStamp, crate::inspect::CopyReport), UpdateError> {
        let stamp = self.copy_stamp(&staged.path)?;
        self.verify_staged(staged)?;
        let report = inspect(&staged.path).map_err(UpdateError::SelfCheck)?;
        if report.version.to_string() != staged.version {
            return Err(UpdateError::SelfCheck(io::Error::other(
                "staged daemon reported a different version",
            )));
        }
        if self.copy_stamp(&staged.path)? != stamp {
            return Err(UpdateError::NothingStaged);
        }
        Ok((stamp, report))
    }

    /// Reads the executable stamp used by the install's before-and-after checks.
    #[cfg(any(feature = "daemon", test))]
    fn copy_stamp(&self, path: &std::path::Path) -> Result<crate::inspect::CopyStamp, UpdateError> {
        let daemon = (self.config.target.platform() == crate::Platform::Darwin)
            .then(|| format!("{}-daemon", self.config.app.as_str()));
        Ok(crate::inspect::CopyStamp::read(path, daemon.as_deref())?)
    }

    /// Refuses updates at or below the release actually installed.
    #[cfg(any(feature = "daemon", test))]
    fn require_newer(staged: &Staged, installed: &semver::Version) -> Result<(), UpdateError> {
        if version::is_newer(&version::parse(&staged.version)?, installed) {
            return Ok(());
        }
        Err(UpdateError::NotNewer {
            candidate: staged.version.clone(),
            current: installed.to_string(),
        })
    }

    /// Rechecks both inspected copies at the exchange boundary.
    #[cfg(any(feature = "daemon", test))]
    fn require_stamps(
        &self,
        staged: &Staged,
        old: &crate::inspect::CopyStamp,
        new: &crate::inspect::CopyStamp,
    ) -> Result<(), UpdateError> {
        if &self.copy_stamp(self.layout.install_path())? != old {
            return Err(UpdateError::RunningCopyChanged);
        }
        if &self.copy_stamp(&staged.path)? != new {
            return Err(UpdateError::NothingStaged);
        }
        Ok(())
    }

    /// Identifies, verifies and syncs `staged` under `lock`, returning its marker.
    ///
    /// # Errors
    ///
    /// The candidate is invalid, changed, previously rolled back or could not be read or synced.
    #[cfg(any(feature = "daemon", test))]
    fn verify_candidate(&self, staged: &Staged, lock: &LockGuard) -> Result<Marker, UpdateError> {
        if !self.staged_location_matches(staged)? {
            return Err(UpdateError::NothingStaged);
        }
        if transaction::was_rolled_back(&self.layout, &staged.version)? {
            return Err(UpdateError::RolledBack {
                version: staged.version.clone(),
            });
        }
        let marker = Marker::new(&staged.version, &staged.path)?;
        if let Err(error) = self.verify_staged(staged) {
            Self::record_bad_candidate(lock, &marker, &error)?;
            return Err(error);
        }
        swap::sync_candidate(
            &marker.incoming,
            &std::path::absolute(self.layout.staging())?,
        )?;
        if !marker.candidate_unchanged()? {
            return Err(UpdateError::NothingStaged);
        }
        Ok(marker)
    }

    /// Checks whether this transaction's candidate reached the install path.
    #[cfg(feature = "daemon")]
    pub(crate) fn other_candidate_installed(&self) -> Result<bool, UpdateError> {
        let lock = self.layout.lock()?;
        let Some(marker) = lock
            .marker()?
            .filter(|marker| marker.version != self.config.current_version)
        else {
            return Ok(false);
        };
        Ok(marker.is_new_copy(self.layout.install_path())?)
    }

    /// Revalidates a retryable staged version using the ordinary install checks.
    #[cfg(feature = "daemon")]
    pub(crate) fn verified_staged(&self, version: &str) -> Result<bool, UpdateError> {
        let lock = self.layout.lock()?;
        Self::require_unreserved(&lock)?;
        let Some(staged) = self
            .read_staged(&lock)?
            .filter(|staged| staged.version == version)
        else {
            return Ok(false);
        };
        self.verify_staged(&staged)?;
        Ok(true)
    }

    /// Discards staged files and inactive backups. A live transaction owns
    /// its staging paths and is left alone.
    ///
    /// # Errors
    ///
    /// The lock, marker or staged files could not be accessed.
    pub fn discard_staged(&self) -> Result<(), UpdateError> {
        let lock = self.layout.lock()?;
        self.discard_unreserved(&lock)
    }

    /// Cleans the staging area under `lock` only when no transaction owns it.
    fn discard_unreserved(&self, lock: &LockGuard) -> Result<(), UpdateError> {
        if lock.marker()?.is_none() {
            match self.layout.try_download_lock() {
                Ok(_download) => lock
                    .directory
                    .remove_tree(std::path::Path::new("download"))?,
                Err(fs::TryLockError::WouldBlock) => {}
                Err(fs::TryLockError::Error(error)) => return Err(error.into()),
            }
            Self::clear_staging(lock)?;
        }
        Ok(())
    }

    /// Checks that the holder of `lock` can modify the staging area.
    fn require_unreserved(lock: &LockGuard) -> Result<(), UpdateError> {
        if lock.marker()?.is_some() {
            return Err(UpdateError::InstallPending);
        }
        Ok(())
    }

    /// Deletes inactive staging files under `lock` after syncing marker removal.
    fn clear_staging(lock: &LockGuard) -> Result<(), UpdateError> {
        for name in ["unpacked", "ready", "backup", "failed"] {
            lock.directory.remove_tree(std::path::Path::new(name))?;
        }
        for name in ["staged.json", "install-at-startup"] {
            lock.directory
                .remove(name.as_ref(), crate::layout::STATE_LIMIT)?;
        }
        Ok(())
    }

    /// Reads the release's feed document and checks it belongs to the
    /// release.
    fn read_feed(&self, release: &release::Release) -> Result<FeedDocument, UpdateError> {
        let name = self.config.app.feed_document_name(self.config.target);
        let missing = || FeedError::Missing { name: name.clone() };
        if !release.has_asset(&name) {
            return Err(missing().into());
        }
        let tag_version = release.version.to_string();
        let url = self.config.source.asset_url(&tag_version, &name);
        let bytes = self
            .client
            .small(&url, MAX_FEED_BYTES)
            .map_err(|error| match error {
                FetchError::NotFound { .. } => UpdateError::from(missing()),
                other => other.into(),
            })?;
        let feed = FeedDocument::parse(&bytes)?;
        if feed.name != tag_version {
            return Err(FeedError::NameMismatch {
                tag: release.tag.clone(),
                name: feed.name,
            }
            .into());
        }
        feed.check_asset(&self.config.source, self.config.app, self.config.target)?;
        Ok(feed)
    }
}

/// Resolves an install's parent without following the copy's own name.
fn resolve_install_path(path: &std::path::Path) -> Result<std::path::PathBuf, UpdateError> {
    let path = std::path::absolute(path)?;
    let name = path.file_name().ok_or(UpdateError::BadInstallPath)?;
    let parent = fs::canonicalize(path.parent().ok_or(UpdateError::BadInstallPath)?)?;
    Ok(parent.join(name))
}
