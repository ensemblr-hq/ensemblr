//! The updater a daemon runs: check, download and verify, install. Each step
//! blocks, so a daemon calls it from a thread of its own.
//!
//! A daemon's loop is: [`Updater::check`], [`Updater::preflight`],
//! [`Updater::download`] when something is available and nothing blocks it,
//! then [`Updater::install`] on the person's Restart, then
//! [`watchdog::spawn`](crate::watchdog::spawn) from the backup's binary and
//! exit. The new daemon calls [`Updater::confirm_started`] once it answers.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::config::{Available, CheckOutcome, Config, Installed, Staged};
use crate::download::{self, MAX_ARTIFACT_BYTES, Progress};
use crate::error::UpdateError;
use crate::feed::{FeedDocument, FeedError};
use crate::fetch::{Client, Conditional, FetchError, MAX_FEED_BYTES, MAX_SIGNATURE_BYTES};
use crate::preflight::{self, Blocked};
use crate::target::Platform;
use crate::verify::{self, VerifyError};
use crate::watchdog::{DEFAULT_DEADLINE, WatchdogArgs};
use crate::{marker, release, swap, version};

#[cfg(test)]
mod tests;

/// Runs one app's updates.
#[derive(Debug)]
pub struct Updater {
    config: Config,
    current: semver::Version,
    client: Client,
}

impl Updater {
    /// An updater for the app `config` describes.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Version`] when the running version isn't strict semver.
    pub fn new(config: Config) -> Result<Self, UpdateError> {
        let current = version::parse(&config.current_version)?;
        let client = Client::new(&config.source);
        Ok(Self {
            config,
            current,
            client,
        })
    }

    /// Whether this copy can be replaced at all. Ask before downloading
    /// anything: a [`Blocked`] copy gets a message and a link, never an
    /// update.
    ///
    /// # Errors
    ///
    /// [`Blocked`] with the reason.
    pub fn preflight(&self) -> Result<(), Blocked> {
        preflight::check(&self.config.install_path)
    }

    /// Asks GitHub for the newest published release and, when it is newer
    /// than the running version, reads and checks its feed document. `etag` is
    /// the list's `ETag` from an earlier check.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Fetch`] when GitHub can't be reached, and the release or
    /// feed error when what it says is unusable: a missing document is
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
        Ok(CheckOutcome::Available(Available {
            version,
            feed,
            etag,
        }))
    }

    /// Downloads and verifies `available`: the signature first, so an unsigned
    /// release costs one small request, then the artifact, its minisign check
    /// and, on macOS, the unzip and the designated-requirement check. A
    /// previous staged update is discarded first. `progress` hears about the
    /// artifact's bytes.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Verify`] for a missing, malformed or wrong signature,
    /// [`UpdateError::Mac`] for a bundle that fails its requirement, and the
    /// download's own errors. Nothing is left staged when it fails.
    pub fn download(
        &self,
        available: &Available,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Staged, UpdateError> {
        let result = self.stage(available, progress);
        if result.is_err() {
            self.discard_staged();
        }
        result
    }

    /// The update a previous run staged and that still applies: its files are
    /// there and its version is newer than the running one. Anything else in
    /// the staging folder is discarded.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Io`] when the staging folder can't be read.
    pub fn staged(&self) -> Result<Option<Staged>, UpdateError> {
        let Ok(text) = fs::read_to_string(self.staged_file()) else {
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

    /// Swaps the staged update in: checks again that the copy can be replaced
    /// and, on macOS, that the staged bundle still meets the requirement,
    /// arms the marker and renames. The old copy is in the backup afterwards.
    /// Spawn the watchdog from the backup's binary with
    /// [`Installed::watchdog`], then exit.
    ///
    /// `restart` is the command the watchdog runs after a rollback, program
    /// first.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Blocked`], [`UpdateError::Mac`] or
    /// [`UpdateError::Swap`]. Unless the swap says otherwise, the old copy is
    /// at the install path and the marker is clear.
    pub fn install(&self, staged: &Staged, restart: Vec<String>) -> Result<Installed, UpdateError> {
        self.preflight()?;
        if !self.applies(staged) {
            return Err(UpdateError::NothingStaged);
        }
        self.check_staged(&staged.path)?;
        let name = self.install_name()?;
        let (backup_dir, failed_dir) = (self.layout("backup"), self.layout("failed"));
        fs::create_dir_all(&backup_dir)?;
        fs::create_dir_all(&failed_dir)?;
        let (backup, failed) = (backup_dir.join(&name), failed_dir.join(&name));
        marker::arm(&self.marker_path(), &staged.version)?;
        if let Err(error) = swap::replace(&self.config.install_path, &staged.path, &backup) {
            let _ = marker::confirm(&self.marker_path());
            return Err(error.into());
        }
        let _ = fs::remove_file(self.staged_file());
        Ok(Installed {
            watchdog: WatchdogArgs {
                current: self.config.install_path.clone(),
                backup: backup.clone(),
                failed,
                marker: self.marker_path(),
                deadline: DEFAULT_DEADLINE,
                restart,
            },
            backup,
        })
    }

    /// Tells the watchdog the new daemon is up. The new daemon calls it once
    /// it answers.
    ///
    /// # Errors
    ///
    /// The file system's error when the marker can't be removed.
    pub fn confirm_started(&self) -> std::io::Result<()> {
        marker::confirm(&self.marker_path())
    }

    /// Deletes whatever is staged: downloads, the unpacked bundle, the record
    /// of it. The backup and the failed copy go too, unless a swap is still
    /// waiting on its marker.
    pub fn discard_staged(&self) {
        for folder in ["download", "unpacked", "ready"] {
            let _ = swap::remove_any(&self.layout(folder));
        }
        let _ = swap::remove_any(&self.staged_file());
        if !marker::is_armed(&self.marker_path()) {
            for folder in ["backup", "failed"] {
                let _ = swap::remove_any(&self.layout(folder));
            }
        }
    }

    /// The marker file the new daemon clears.
    #[must_use]
    pub fn marker_path(&self) -> PathBuf {
        self.layout("pending-install")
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

    /// Everything [`Updater::download`] does, without the cleanup on failure.
    fn stage(
        &self,
        available: &Available,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Staged, UpdateError> {
        let feed = &available.feed;
        feed.check_asset(&self.config.source, self.config.app, self.config.target)?;
        if !version::is_newer(&version::parse(&feed.name)?, &self.current) {
            return Err(UpdateError::NotNewer {
                current: self.config.current_version.clone(),
                candidate: feed.name.clone(),
            });
        }
        download::prepare_staging(&self.config.staging_dir, &self.config.install_path)?;
        self.discard_staged();
        let artifact_name = self
            .config
            .app
            .artifact_name(&feed.name, self.config.target);
        let signature = self.signature(&artifact_name, &feed.url)?;
        let download_dir = self.layout("download");
        fs::create_dir_all(&download_dir)?;
        let artifact = download_dir.join(&artifact_name);
        download::download(
            &self.client,
            &feed.url,
            &artifact,
            MAX_ARTIFACT_BYTES,
            progress,
        )?;
        verify::verify_file(&artifact, &signature, &self.config.public_key)?;
        let path = self.unpack(&artifact, &feed.name)?;
        let staged = Staged {
            version: feed.name.clone(),
            path,
        };
        fs::write(
            self.staged_file(),
            serde_json::to_vec(&staged).unwrap_or_default(),
        )?;
        let _ = swap::remove_any(&download_dir);
        Ok(staged)
    }

    /// Fetches the signature that sits beside the artifact at `artifact_url`.
    fn signature(&self, artifact: &str, artifact_url: &str) -> Result<String, UpdateError> {
        let url = format!("{artifact_url}.minisig");
        let bytes = self
            .client
            .small(&url, MAX_SIGNATURE_BYTES)
            .map_err(|error| match error {
                FetchError::NotFound { .. } => UpdateError::from(VerifyError::SignatureMissing {
                    artifact: artifact.to_owned(),
                }),
                other => other.into(),
            })?;
        String::from_utf8(bytes)
            .map_err(|error| VerifyError::SignatureMalformed(error.to_string()).into())
    }

    /// Turns a verified artifact into what [`Updater::install`] swaps in: the
    /// unpacked and checked bundle on macOS, the executable AppImage on
    /// Linux.
    fn unpack(&self, artifact: &Path, version: &str) -> Result<PathBuf, UpdateError> {
        match self.config.target.platform() {
            Platform::Linux => {
                let ready = self.layout("ready");
                fs::create_dir_all(&ready)?;
                let destination =
                    ready.join(self.config.app.artifact_name(version, self.config.target));
                fs::set_permissions(artifact, fs::Permissions::from_mode(0o755))?;
                fs::rename(artifact, &destination)?;
                Ok(destination)
            }
            Platform::Darwin => self.unpack_bundle(artifact, version),
        }
    }

    /// Unzips the macOS artifact with `ditto` and checks the bundle.
    #[cfg(target_os = "macos")]
    fn unpack_bundle(&self, artifact: &Path, version: &str) -> Result<PathBuf, UpdateError> {
        let folder = self.layout("unpacked").join(version);
        fs::create_dir_all(&folder)?;
        crate::mac::unzip(artifact, &folder)?;
        let bundle = crate::mac::find_bundle(&folder, &self.config.app.bundle_name())?;
        self.check_staged(&bundle)?;
        Ok(bundle)
    }

    /// A macOS update can only be staged on macOS.
    #[cfg(not(target_os = "macos"))]
    fn unpack_bundle(&self, _artifact: &Path, _version: &str) -> Result<PathBuf, UpdateError> {
        Err(UpdateError::Unsupported(self.config.target))
    }

    /// Checks the staged copy again before it goes in: a bundle meets the
    /// requirement, an AppImage is an executable file.
    fn check_staged(&self, path: &Path) -> Result<(), UpdateError> {
        match self.config.target.platform() {
            Platform::Linux => {
                let mode = fs::metadata(path)?.permissions().mode();
                if mode & 0o111 == 0 {
                    return Err(UpdateError::Io(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "the staged AppImage is not executable",
                    )));
                }
                Ok(())
            }
            Platform::Darwin => self.check_bundle(path),
        }
    }

    /// The staged bundle against the requirement: the configured one, or the
    /// running app's own designated requirement.
    #[cfg(target_os = "macos")]
    fn check_bundle(&self, bundle: &Path) -> Result<(), UpdateError> {
        let requirement = match &self.config.requirement {
            Some(requirement) => requirement.clone(),
            None => crate::mac::designated_requirement(&self.config.install_path)?,
        };
        Ok(crate::mac::check_requirement(bundle, &requirement)?)
    }

    /// A macOS bundle can only be checked on macOS.
    #[cfg(not(target_os = "macos"))]
    fn check_bundle(&self, _bundle: &Path) -> Result<(), UpdateError> {
        Err(UpdateError::Unsupported(self.config.target))
    }

    /// Whether `staged` is still there, inside the staging folder, and newer
    /// than the running version.
    fn applies(&self, staged: &Staged) -> bool {
        staged.path.starts_with(&self.config.staging_dir)
            && staged.path.symlink_metadata().is_ok()
            && version::parse(&staged.version)
                .is_ok_and(|candidate| version::is_newer(&candidate, &self.current))
    }

    /// The install path's file name, which the backup and the failed copy keep.
    fn install_name(&self) -> Result<std::ffi::OsString, UpdateError> {
        self.config
            .install_path
            .file_name()
            .map(std::ffi::OsString::from)
            .ok_or_else(|| {
                UpdateError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "the install path has no file name",
                ))
            })
    }

    /// A path in the staging folder.
    fn layout(&self, name: &str) -> PathBuf {
        self.config.staging_dir.join(name)
    }

    /// The file that records the staged update.
    fn staged_file(&self) -> PathBuf {
        self.layout("staged.json")
    }
}
