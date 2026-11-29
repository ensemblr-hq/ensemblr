//! The updater a daemon runs: check, download and verify, install. Each step
//! blocks, so a daemon calls it from a thread of its own.
//!
//! A daemon's loop is: [`Updater::check`], [`Updater::preflight`],
//! [`Updater::download`] when something is available and nothing blocks it,
//! then on the person's Restart [`Updater::begin_install`],
//! [`watchdog::spawn`](crate::watchdog::spawn) from the running binary,
//! [`PendingInstall::commit`] and exit. The new daemon calls
//! [`Updater::recover`] and then [`Updater::confirm_started`] once it answers.

use crate::config::{CheckOutcome, Config, Staged};
use crate::error::UpdateError;
use crate::feed::{FeedDocument, FeedError};
use crate::fetch::{Client, Conditional, FetchError, MAX_FEED_BYTES};
use crate::install::PendingInstall;
use crate::layout::Layout;
use crate::marker::{self, Marker};
use crate::preflight::{self, Blocked};
use crate::transaction::{self, Outcome};
use crate::watchdog::{DEFAULT_DEADLINE, WatchdogArgs};
use crate::{release, swap, version};
use std::fs;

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
    /// An install is pending and its watchdog still has time, or it is this
    /// very version's, so [`Updater::confirm_started`] is the caller's next
    /// step.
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

impl Updater {
    /// An updater for the app `config` describes.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Version`] when the running version isn't strict semver,
    /// and [`UpdateError::BadInstallPath`] when the install path has no file
    /// name.
    pub fn new(config: Config) -> Result<Self, UpdateError> {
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
        if transaction::rolled_back_version(&self.layout).as_deref() == Some(feed.name.as_str()) {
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
        let Ok(text) = fs::read_to_string(self.layout.staged_file()) else {
            return Ok(None);
        };
        let staged = serde_json::from_str::<Staged>(&text)
            .ok()
            .filter(|staged| self.applies(staged));
        if staged.is_none() {
            self.discard_staged();
        }
        Ok(staged)
    }

    /// Starts an install: checks that the copy can be replaced, verifies the
    /// staged update again (on Linux the AppImage against its signature, on
    /// macOS the bundle against the requirement and the release), and arms the
    /// marker. Nothing is swapped yet.
    ///
    /// Spawn the watchdog from [`PendingInstall::watchdog_args`], and only
    /// when that worked call [`PendingInstall::commit`]; when it didn't, call
    /// [`PendingInstall::abort`]. `restart` is the command the watchdog runs
    /// after a rollback, program first.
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
        restart: Vec<String>,
    ) -> Result<PendingInstall, UpdateError> {
        self.preflight()?;
        if !self.applies(staged) {
            return Err(UpdateError::NothingStaged);
        }
        self.verify_staged(staged)?;
        let _lock = self.layout.lock()?;
        if marker::read(&self.layout.marker())?.is_some() {
            return Err(UpdateError::InstallPending);
        }
        for folder in [self.layout.backup(), self.layout.failed()] {
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
        }
        let marker = Marker::new(&staged.version, &staged.path)?;
        marker::arm(&self.layout.marker(), &marker)?;
        let watchdog = WatchdogArgs {
            staging: self.config.staging_dir.clone(),
            install_path: self.config.install_path.clone(),
            id: marker.id.clone(),
            deadline: DEFAULT_DEADLINE,
            restart,
        };
        Ok(PendingInstall::new(self.layout.clone(), marker, watchdog))
    }

    /// Tells the watchdog the new daemon is up, once it answers: clears the
    /// marker if it is for the version this daemon runs. A marker for another
    /// version is another install's and stays. Returns whether it cleared
    /// one.
    ///
    /// # Errors
    ///
    /// The file system's error when the lock or the marker can't be used.
    pub fn confirm_started(&self) -> std::io::Result<bool> {
        transaction::confirm(&self.layout, &self.config.current_version)
    }

    /// What a daemon does at start-up, before it confirms: finds an install
    /// whose watchdog is gone and settles it by what is on disk. A new copy at
    /// the install path is rolled back, an empty install path is filled from
    /// the backup, a swap that never happened only loses its marker. An install
    /// still within its watchdog's time, or for this very version, is left
    /// alone.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Swap`] when the old copy can't be put back or found,
    /// [`UpdateError::Io`] when the marker or the lock can't be used.
    pub fn recover(&self) -> Result<Recovery, UpdateError> {
        self.recover_at(marker::now_secs())
    }

    /// [`Updater::recover`] with the time, in seconds since the epoch, as a
    /// parameter.
    pub(crate) fn recover_at(&self, now: u64) -> Result<Recovery, UpdateError> {
        let lock = self.layout.lock()?;
        let Some(marker) = marker::read(&self.layout.marker())? else {
            return Ok(Recovery::Idle);
        };
        let age = now.saturating_sub(marker.armed_at);
        let stale = age > DEFAULT_DEADLINE.as_secs() + IN_FLIGHT_GRACE_SECS;
        if marker.version == self.config.current_version || !stale {
            return Ok(Recovery::InFlight);
        }
        let outcome = transaction::settle(&self.layout, &marker, &lock)?;
        Ok(Recovery::Settled(outcome))
    }

    /// Deletes whatever is staged: downloads, the unpacked bundle, the AppImage
    /// and the record of it. The backup and the failed copy go too, unless a
    /// swap is still waiting on its marker. The record of a rolled-back
    /// version stays.
    pub fn discard_staged(&self) {
        for folder in [
            self.layout.download_dir(),
            self.layout.unpacked_dir(),
            self.layout.ready_dir(),
        ] {
            let _ = swap::remove_any(&folder);
        }
        let _ = swap::remove_any(&self.layout.staged_file());
        if !self.layout.marker().exists() {
            for copy in [self.layout.backup(), self.layout.failed()] {
                let _ = swap::remove_any(&copy);
            }
        }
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
