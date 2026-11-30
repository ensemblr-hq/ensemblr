//! The updater a daemon runs: check, download and verify, install. Each step
//! blocks, so a daemon calls it from a thread of its own.
//!
use std::ffi::OsString;
use std::{fs, io};

use crate::config::{CheckOutcome, Config, Staged};
use crate::error::UpdateError;
use crate::feed::{FeedDocument, FeedError};
use crate::fetch::{Client, Conditional, FetchError, MAX_FEED_BYTES};
use crate::install::PendingInstall;
use crate::layout::{Layout, LockGuard};
use crate::marker::{self, Marker};
use crate::preflight::{self, Blocked};
use crate::transaction::{self, Outcome};
use crate::watchdog::{DEFAULT_DEADLINE, WatchdogArgs};
use crate::{release, swap, version};

mod stage;
#[cfg(test)]
mod tests;

/// How long past the watchdog's deadline an install is still taken to be in
/// flight, in seconds.
const IN_FLIGHT_GRACE_SECS: u64 = 30;

/// What [`Updater::recover`] found at start-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// No install is pending.
    Idle,
    /// An install is pending and its watchdog still has time.
    InFlight,
    /// A pending install was stale, and was settled.
    Settled(Outcome),
}

/// Runs one app's updates.
#[derive(Debug)]
pub struct Updater {
    config: Config,
    current: semver::Version,
    client: Client,
    layout: Layout,
}

/// Startup's decision for a candidate already at the install path.
#[cfg(feature = "daemon")]
pub(crate) enum CandidateAttempt {
    Supervised,
    Retry(WatchdogArgs, String),
    Relaunch,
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
    /// says. Ask before downloading anything: a [`Blocked`] copy gets a
    /// message and a link, never an update.
    ///
    /// # Errors
    ///
    /// [`Blocked`] with the reason, a staging folder on another volume
    /// included.
    pub fn preflight(&self) -> Result<(), Blocked> {
        preflight::check(&self.config.install_path, &self.config.staging_dir)
    }

    /// Requires `running` to identify the copy still present at the install path.
    ///
    /// # Errors
    ///
    /// [`UpdateError::RunningCopyChanged`] if there is no verified match.
    pub fn require_running_copy(&self, running: Option<(u64, u64)>) -> Result<(), UpdateError> {
        if running.is_some_and(|expected| {
            marker::identity(self.layout.install_path()).ok() == Some(expected)
        }) {
            Ok(())
        } else {
            Err(UpdateError::RunningCopyChanged)
        }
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
        if transaction::was_rolled_back(&self.layout, &feed.name)? {
            return Ok(CheckOutcome::RolledBack { version, etag });
        }
        Ok(CheckOutcome::Available(crate::config::Available {
            version,
            feed,
            etag,
        }))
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
    fn read_staged(&self, _lock: &LockGuard) -> io::Result<Option<Staged>> {
        match fs::read(self.layout.staged_file()) {
            Ok(bytes) => Ok(serde_json::from_slice::<Staged>(&bytes)
                .ok()
                .filter(|staged| self.applies(staged))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Records a request to install `staged` the next time the daemon starts.
    ///
    /// # Errors
    ///
    /// The staged update no longer verifies or the request could not be written.
    pub fn defer_install(&self, staged: &Staged) -> Result<(), UpdateError> {
        let lock = self.layout.lock()?;
        self.require_unreserved(&lock)?;
        if self.read_staged(&lock)?.as_ref() != Some(staged) {
            return Err(UpdateError::NothingStaged);
        }
        self.verify_staged(staged)?;
        marker::write_atomic(&self.layout.deferred_file(), staged.version.as_bytes())?;
        Ok(())
    }

    /// Returns the requested staged update at daemon startup, if still valid
    /// and no install is already in flight. Run the usual watchdog-backed
    /// install sequence before serving clients.
    ///
    /// # Errors
    ///
    /// The staging lock or request could not be read.
    pub fn deferred_install(&self) -> Result<Option<Staged>, UpdateError> {
        let lock = self.layout.lock()?;
        if marker::read(&self.layout.marker())?.is_some() {
            return Ok(None);
        }
        let requested = match fs::read(self.layout.deferred_file()) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        Ok(self
            .read_staged(&lock)?
            .filter(|staged| staged.version.as_bytes() == requested))
    }

    /// Starts an install: checks that the copy can be replaced, verifies the
    /// staged update again (on Linux the AppImage against its signature, on
    /// macOS the bundle against the requirement and the release), and arms the
    /// marker. Nothing is swapped yet.
    ///
    /// Start a watchdog from the original installed copy with
    /// [`PendingInstall::watchdog_args`], then call [`PendingInstall::commit`].
    /// If spawn fails, call [`PendingInstall::abort`]. The watchdog runs
    /// `restart` after rollback, with the program first.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Blocked`], [`UpdateError::NothingStaged`],
    /// [`UpdateError::Verify`] or [`UpdateError::Mac`] when the staged copy
    /// isn't trusted any more, and [`UpdateError::InstallPending`] when
    /// another install's marker is there.
    pub fn begin_install(
        &self,
        staged: &Staged,
        restart: Vec<OsString>,
    ) -> Result<PendingInstall, UpdateError> {
        let lock = self.layout.lock()?;
        self.require_unreserved(&lock)?;
        let deferred = match fs::read(self.layout.deferred_file()) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        marker::clear(&self.layout.deferred_file())?;
        self.preflight()?;
        let mut marker = self.verify_candidate(staged, &lock)?;
        marker.old_version.clone_from(&self.config.current_version);
        marker.old_ino = Some(marker::inode(self.layout.install_path())?);
        marker::sync_parent(&self.layout.marker())?;
        swap::remove_any(&self.layout.backup())?;
        for folder in [self.layout.backup(), self.layout.failed()] {
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
        }
        let watchdog = WatchdogArgs {
            staging: std::path::absolute(&self.config.staging_dir)?,
            install_path: std::path::absolute(&self.config.install_path)?,
            id: marker.id.clone(),
            deadline: DEFAULT_DEADLINE,
            restart,
        };
        marker.armed_at = marker::now_secs();
        marker::arm(&self.layout.marker(), &marker)?;
        Ok(PendingInstall::new(
            self.layout.clone(),
            marker,
            watchdog,
            deferred,
        ))
    }

    /// Identifies, verifies and syncs the candidate reserved under `lock`.
    fn verify_candidate(&self, staged: &Staged, _lock: &LockGuard) -> Result<Marker, UpdateError> {
        if !self.applies(staged) {
            return Err(UpdateError::NothingStaged);
        }
        if transaction::was_rolled_back(&self.layout, &staged.version)? {
            return Err(UpdateError::RolledBack {
                version: staged.version.clone(),
            });
        }
        let marker = Marker::new(&staged.version, &staged.path)?;
        self.verify_staged(staged)?;
        swap::sync_candidate(
            &marker.incoming,
            &std::path::absolute(self.layout.staging())?,
        )?;
        if !marker.candidate_unchanged()? {
            return Err(UpdateError::NothingStaged);
        }
        Ok(marker)
    }

    /// Confirms that this version started from the installed candidate.
    ///
    /// # Errors
    ///
    /// The staging lock or marker could not be used or synced.
    pub fn confirm_started(&self) -> Result<bool, UpdateError> {
        transaction::confirm(&self.layout, &self.config.current_version)
    }

    /// Leaves a fresh install for its watchdog. For a stale install, confirms
    /// the running candidate or settles the interrupted transaction.
    /// Call again before each update check while a marker remains, so
    /// recovery can retry any rollback history that could not be recorded.
    ///
    /// # Errors
    ///
    /// The transaction could not be read or settled.
    pub fn recover(&self) -> Result<Recovery, UpdateError> {
        self.recover_at(marker::now_secs())
    }

    /// Checks whether this daemon is stale and the installed candidate must take over.
    #[cfg(feature = "daemon")]
    pub(crate) fn other_candidate_installed(&self) -> Result<bool, UpdateError> {
        Ok(self
            .installed_candidate()?
            .is_some_and(|version| version != self.config.current_version))
    }

    /// Returns the pending version only while its candidate actually occupies the install path.
    #[cfg(feature = "daemon")]
    pub(crate) fn installed_candidate(&self) -> Result<Option<String>, UpdateError> {
        let _lock = self.layout.lock()?;
        Ok(marker::read(&self.layout.marker())?
            .filter(|marker| marker.is_new_copy(self.layout.install_path()))
            .map(|marker| marker.version))
    }

    /// Reserves a single retry without a live watchdog before opening any store.
    /// If that start did not confirm, the next start restores the original copy under the lock.
    #[cfg(feature = "daemon")]
    pub(crate) fn candidate_attempt(&self) -> Result<CandidateAttempt, UpdateError> {
        let lock = self.layout.lock()?;
        let marker_path = self.layout.marker();
        let Some(mut current) = marker::read(&marker_path)? else {
            return Ok(CandidateAttempt::Relaunch);
        };
        if current.version != self.config.current_version
            || !current.is_new_copy(self.layout.install_path())
        {
            return Ok(CandidateAttempt::Relaunch);
        }
        if current.retried_start {
            transaction::settle(&self.layout, &current, &lock)?;
            return Ok(CandidateAttempt::Relaunch);
        }
        if crate::watchdog::acknowledged(&self.layout, &current.id)? {
            return Ok(CandidateAttempt::Supervised);
        }
        current.retried_start = true;
        marker::arm(&marker_path, &current)?;
        Ok(CandidateAttempt::Retry(
            WatchdogArgs {
                staging: std::path::absolute(self.layout.staging())?,
                install_path: std::path::absolute(self.layout.install_path())?,
                id: current.id,
                deadline: DEFAULT_DEADLINE,
                restart: Vec::new(),
            },
            current.old_version,
        ))
    }

    /// Checks whether rollback history can be read during startup.
    #[cfg(feature = "daemon")]
    pub(crate) fn check_history(&self) -> io::Result<()> {
        transaction::was_rolled_back(&self.layout, &self.config.current_version).map(drop)
    }

    /// Leaves a candidate's marker intact until the daemon has actually started.
    #[cfg(feature = "daemon")]
    pub(crate) fn recover_for_daemon(&self) -> Result<Recovery, UpdateError> {
        self.recover_inner(marker::now_secs(), false)
    }

    /// Revalidates a retryable staged version using the ordinary install checks.
    #[cfg(feature = "daemon")]
    pub(crate) fn verified_staged(&self, version: &str) -> Result<bool, UpdateError> {
        let lock = self.layout.lock()?;
        self.require_unreserved(&lock)?;
        let Some(staged) = self
            .read_staged(&lock)?
            .filter(|staged| staged.version == version)
        else {
            return Ok(false);
        };
        self.verify_staged(&staged)?;
        Ok(true)
    }

    /// [`Updater::recover`] with the time, in seconds since the epoch, as a
    /// parameter.
    pub(crate) fn recover_at(&self, now: u64) -> Result<Recovery, UpdateError> {
        self.recover_inner(now, true)
    }

    /// Settles stale markers while optionally reserving confirmation for a listening daemon.
    fn recover_inner(&self, now: u64, confirm: bool) -> Result<Recovery, UpdateError> {
        let lock = self.layout.lock()?;
        let Some(marker) = marker::read(&self.layout.marker())? else {
            return Ok(Recovery::Idle);
        };
        let age = now.saturating_sub(marker.armed_at);
        let stale = age > DEFAULT_DEADLINE.as_secs() + IN_FLIGHT_GRACE_SECS;
        let interrupted = !confirm && !self.layout.install_path().try_exists()?;
        if (!stale && !interrupted)
            || crate::watchdog::acknowledged(&self.layout, &marker.id)?
            || (!confirm && marker.is_new_copy(self.layout.install_path()))
        {
            return Ok(Recovery::InFlight);
        }
        if marker.version == self.config.current_version
            && transaction::confirm_locked(&self.layout, &marker, &lock)?
        {
            return Ok(Recovery::Settled(Outcome::Confirmed));
        }
        let outcome = transaction::settle(&self.layout, &marker, &lock)?;
        Ok(Recovery::Settled(outcome))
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
        if marker::read(&self.layout.marker())?.is_none() {
            match self.layout.try_download_lock() {
                Ok(_download) => swap::remove_any(&self.layout.download_dir())?,
                Err(fs::TryLockError::WouldBlock) => {}
                Err(fs::TryLockError::Error(error)) => return Err(error.into()),
            }
            self.clear_staging(lock)?;
        }
        Ok(())
    }

    /// Checks that the holder of `lock` can modify the staging area.
    fn require_unreserved(&self, _lock: &LockGuard) -> Result<(), UpdateError> {
        if marker::read(&self.layout.marker())?.is_some() {
            return Err(UpdateError::InstallPending);
        }
        Ok(())
    }

    /// Deletes inactive staging files under `lock` after syncing marker removal.
    fn clear_staging(&self, _lock: &LockGuard) -> Result<(), UpdateError> {
        marker::sync_parent(&self.layout.marker())?;
        for path in [
            self.layout.unpacked_dir(),
            self.layout.ready_dir(),
            self.layout.staged_file(),
            self.layout.deferred_file(),
            self.layout.backup(),
            self.layout.failed(),
        ] {
            swap::remove_any(&path)?;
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

/// Resolves the install target, including a symlinked AppImage. An absent
/// copy can still be recovered if its parent exists.
fn resolve_install_path(path: &std::path::Path) -> Result<std::path::PathBuf, UpdateError> {
    let mut path = std::path::absolute(path)?;
    for _ in 0..40 {
        let name = path.file_name().ok_or(UpdateError::BadInstallPath)?;
        match fs::canonicalize(&path) {
            Ok(resolved) => return Ok(resolved),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let parent = fs::canonicalize(path.parent().ok_or(UpdateError::BadInstallPath)?)?;
        match fs::read_link(&path) {
            Ok(target) => path = parent.join(target),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::InvalidInput | io::ErrorKind::NotFound
                ) =>
            {
                return Ok(parent.join(name));
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(UpdateError::BadInstallPath)
}
