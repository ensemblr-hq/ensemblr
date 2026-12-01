//! Downloading an update into the staging folder, trusting it, and checking
//! again before it goes in.

use std::fs::{self, TryLockError};
use std::ops::ControlFlow;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::Updater;
use crate::config::{Available, Staged, Step};
use crate::download::{self, DownloadError, MAX_ARTIFACT_BYTES, Progress};
use crate::error::UpdateError;
use crate::fetch::{FetchError, MAX_SIGNATURE_BYTES};
use crate::target::{App, Platform};
use crate::transaction;
use crate::verify::{self, VerifyError};
use crate::version;

impl Updater {
    /// Downloads and verifies `available`: the signature first, so an unsigned
    /// release costs one small request, then the artifact, its minisign check
    /// and, on macOS, the unzip and the checks of the bundle. A previous staged
    /// update is discarded first.
    ///
    /// `on_step` hears about the download's progress and the check's; it can
    /// stop the work by returning [`ControlFlow::Break`], which ends in
    /// [`UpdateError::Cancelled`] with the partial download deleted.
    ///
    /// # Errors
    ///
    /// [`UpdateError::Verify`] for a missing, malformed, wrong or misnamed
    /// signature, [`UpdateError::Mac`] for a bundle that fails its
    /// requirement or isn't the release's, [`UpdateError::RolledBack`] for a
    /// version that was installed and rolled back, and the download's own
    /// errors. Nothing is left staged when it fails.
    pub fn download(
        &self,
        available: &Available,
        on_step: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Staged, UpdateError> {
        let feed = &available.feed;
        feed.check_asset(&self.config.source, self.config.app, self.config.target)?;
        if !version::is_newer(&version::parse(&feed.name)?, &self.current) {
            return Err(UpdateError::NotNewer {
                current: self.config.current_version.clone(),
                candidate: feed.name.clone(),
            });
        }
        if transaction::was_rolled_back(&self.layout, &feed.name)? {
            return Err(UpdateError::RolledBack {
                version: feed.name.clone(),
            });
        }
        download::prepare_staging(&self.config.staging_dir, &self.config.install_path)?;
        let download_parent = self.layout.download_dir();
        let (download_lock, download_dir) = {
            let lock = self.layout.lock()?;
            Self::require_unreserved(&lock)?;
            let download_lock = self
                .layout
                .try_download_lock()
                .map_err(|error| match error {
                    TryLockError::WouldBlock => UpdateError::DownloadPending,
                    TryLockError::Error(error) => error.into(),
                })?;
            lock.directory.remove_tree(Path::new("download"))?;
            Self::clear_staging(&lock)?;
            lock.directory.child(Path::new("download/transfer"), true)?;
            (download_lock, download_parent.join("transfer"))
        };
        let result = self.transfer(feed, &download_dir, on_step);
        let _ = download_lock.directory.remove_tree(Path::new("download"));
        result
    }

    /// Downloads and verifies the artifact named by `feed` inside `folder`.
    fn transfer(
        &self,
        feed: &crate::FeedDocument,
        folder: &Path,
        on_step: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Staged, UpdateError> {
        if on_step(Step::Downloading(Progress {
            received: 0,
            total: None,
        }))
        .is_break()
        {
            return Err(UpdateError::Cancelled);
        }
        let artifact_name = self
            .config
            .app
            .artifact_name(&feed.name, self.config.target);
        let signature = self.signature(&artifact_name, &feed.name)?;
        let artifact = folder.join(&artifact_name);
        let directory = self.layout.private_parent(&artifact, false)?;
        download::download_in(
            &self.client,
            &feed.url,
            &directory,
            artifact_name.as_ref(),
            MAX_ARTIFACT_BYTES,
            &mut |progress| on_step(Step::Downloading(progress)),
        )
        .map_err(|error| match error {
            DownloadError::Cancelled => UpdateError::Cancelled,
            other => other.into(),
        })?;
        let artifact_file = directory.file(
            artifact_name.as_ref(),
            rustix::fs::OFlags::RDONLY,
            MAX_ARTIFACT_BYTES,
        )?;
        verify::verify_reader(
            artifact_file,
            &signature,
            &self.config.public_key,
            &artifact_name,
            &mut || on_step(Step::Verifying),
        )
        .map_err(lift_verify)?;
        if on_step(Step::Unpacking).is_break() {
            return Err(UpdateError::Cancelled);
        }
        self.publish_staged(&artifact, &signature, &feed.name)
    }

    /// Publishes the verified `artifact` and its signature for `version`
    /// while no install has reserved the staging paths.
    fn publish_staged(
        &self,
        artifact: &Path,
        signature: &str,
        version: &str,
    ) -> Result<Staged, UpdateError> {
        let lock = self.layout.lock()?;
        Self::require_unreserved(&lock)?;
        Self::clear_staging(&lock)?;
        let result = self.unpack(artifact, signature, version).and_then(|path| {
            let staged = Staged {
                version: version.to_owned(),
                path,
            };
            lock.directory.write(
                "staged.json".as_ref(),
                &serde_json::to_vec(&staged)?,
                crate::layout::STATE_LIMIT,
            )?;
            Ok(staged)
        });
        if result.is_err() {
            Self::clear_staging(&lock)?;
        }
        result
    }

    /// Fetches the signature that sits beside the artifact `artifact` of the
    /// release `version`.
    fn signature(&self, artifact: &str, version: &str) -> Result<String, UpdateError> {
        let url = self
            .config
            .source
            .asset_url(version, &App::signature_name(artifact));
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

    /// Turns a verified artifact into what the daemon swaps in:
    /// the unpacked and checked bundle on macOS, the executable AppImage with
    /// its signature beside it on Linux.
    pub(super) fn unpack(
        &self,
        artifact: &Path,
        signature: &str,
        version: &str,
    ) -> Result<PathBuf, UpdateError> {
        match self.config.target.platform() {
            Platform::Linux => {
                let destination = self.staged_location(version);
                let from = self.layout.private_parent(artifact, false)?;
                let into = self.layout.private_parent(&destination, true)?;
                let source = artifact
                    .file_name()
                    .ok_or(std::io::ErrorKind::InvalidInput)
                    .map_err(std::io::Error::from)?;
                let name = destination
                    .file_name()
                    .ok_or(std::io::ErrorKind::InvalidInput)
                    .map_err(std::io::Error::from)?;
                let sig = signature_beside(&destination);
                let sig = sig
                    .file_name()
                    .ok_or(std::io::ErrorKind::InvalidInput)
                    .map_err(std::io::Error::from)?;
                from.file(source, rustix::fs::OFlags::RDONLY, MAX_ARTIFACT_BYTES)?
                    .set_permissions(fs::Permissions::from_mode(0o700))?;
                into.write(sig, signature.as_bytes(), MAX_SIGNATURE_BYTES)?;
                from.move_file(source, &into, name, MAX_ARTIFACT_BYTES)?;
                Ok(destination)
            }
            Platform::Darwin => self.unpack_bundle(artifact, version),
        }
    }

    /// Unzips the macOS artifact with `ditto` and checks the bundle.
    #[cfg(target_os = "macos")]
    fn unpack_bundle(&self, artifact: &Path, version: &str) -> Result<PathBuf, UpdateError> {
        let folder = self.layout.unpacked_dir().join(version);
        self.layout.private_parent(&folder.join("bundle"), true)?;
        crate::mac::unzip(artifact, &folder)?;
        let bundle = crate::mac::find_bundle(&folder, &self.config.app.bundle_name())?;
        self.check_bundle(&bundle, version)?;
        Ok(bundle)
    }

    /// A macOS update can only be staged on macOS.
    #[cfg(not(target_os = "macos"))]
    fn unpack_bundle(&self, _artifact: &Path, _version: &str) -> Result<PathBuf, UpdateError> {
        Err(UpdateError::Unsupported(self.config.target))
    }

    /// Where the update for `version` is staged: the AppImage in `ready` on
    /// Linux, the bundle in the version's folder under `unpacked` on macOS.
    pub(super) fn staged_location(&self, version: &str) -> PathBuf {
        match self.config.target.platform() {
            Platform::Linux => self
                .layout
                .ready_dir()
                .join(self.config.app.artifact_name(version, self.config.target)),
            Platform::Darwin => self
                .layout
                .unpacked_dir()
                .join(version)
                .join(self.config.app.bundle_name()),
        }
    }

    /// Whether `staged` is still the update this updater staged: it is where
    /// its version's update goes, nothing in the way is a symlink, it is still
    /// inside the staging folder once every link is resolved, and its version
    /// is newer than the running one. The record is a file in a folder the
    /// user can write, so none of it is taken on trust.
    ///
    /// # Errors
    ///
    /// Returns any staging path error that does not establish absence.
    pub(super) fn applies(&self, staged: &Staged) -> std::io::Result<bool> {
        let newer = version::parse(&staged.version)
            .is_ok_and(|candidate| version::is_newer(&candidate, &self.current));
        if !newer {
            return Ok(false);
        }
        self.staged_location_matches(staged)
    }

    /// Checks that `staged` names the expected private artifact for its strict version.
    ///
    /// # Errors
    ///
    /// Returns any staging path error that does not establish absence.
    pub(super) fn staged_location_matches(&self, staged: &Staged) -> std::io::Result<bool> {
        if version::parse(&staged.version).is_err()
            || staged.path != self.staged_location(&staged.version)
        {
            return Ok(false);
        }
        match self.confined(&staged.path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            result => result,
        }
    }

    /// Retires `record` when its expected candidate or signature is absent under
    /// `lock` and its original has already been verified. Returns whether it retired.
    #[cfg(any(feature = "daemon", test))]
    pub(super) fn retire_missing_forward(
        &self,
        lock: &crate::layout::LockGuard,
        record: &crate::marker::Marker,
        staged: &Staged,
    ) -> Result<bool, UpdateError> {
        use std::io;
        if staged.path != self.staged_location(&staged.version)
            || !lock.directory.still_at(self.layout.staging())?
        {
            return Ok(false);
        }
        let relative = staged
            .path
            .strip_prefix(self.layout.staging())
            .map_err(io::Error::other)?;
        let parent = relative.parent().ok_or(UpdateError::BadInstallPath)?;
        let missing = match lock.directory.child(parent, false) {
            Ok(parent) => self.remove_incomplete_candidate(&parent, record, relative)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => true,
            Err(error) => return Err(error.into()),
        };
        if !missing {
            return Ok(false);
        }
        Self::forget_forward_offer(lock, staged)?;
        lock.clear()?;
        tracing::info!(version = %record.version, "retired unfinished update with a missing staged file");
        Ok(true)
    }

    /// Removes the remaining verified file from an incomplete forward attempt.
    /// Returns false if the expected entries are present or a copy has changed.
    #[cfg(any(feature = "daemon", test))]
    fn remove_incomplete_candidate(
        &self,
        parent: &crate::layout::PrivateDir,
        record: &crate::marker::Marker,
        relative: &Path,
    ) -> Result<bool, UpdateError> {
        let leaf = relative.file_name().ok_or(UpdateError::BadInstallPath)?;
        let missing = parent.entry_missing(leaf)?;
        if self.config.target.platform() == Platform::Darwin {
            return Ok(missing);
        }
        let signature = signature_beside(relative);
        let signature = signature.file_name().ok_or(UpdateError::BadInstallPath)?;
        let signed = parent.check_optional(signature, MAX_SIGNATURE_BYTES)?;
        if missing {
            parent.remove(signature, MAX_SIGNATURE_BYTES)?;
            return Ok(true);
        }
        if signed || !record.is_new_copy(&record.incoming)? {
            return Ok(false);
        }
        let mut file = parent.copy_file(leaf, MAX_ARTIFACT_BYTES)?;
        let digest = crate::inspect::appimage_hash(&mut file)?;
        if record.candidate_digest != Some(digest) {
            return Ok(false);
        }
        parent.remove_copy(leaf, MAX_ARTIFACT_BYTES)?;
        Ok(true)
    }

    /// Removes only the staged and deferred records that still name this attempt.
    #[cfg(any(feature = "daemon", test))]
    fn forget_forward_offer(
        lock: &crate::layout::LockGuard,
        staged: &Staged,
    ) -> Result<(), UpdateError> {
        use crate::layout::STATE_LIMIT;
        for name in ["staged.json", "install-at-startup"] {
            let bytes = match lock.directory.read(name.as_ref(), STATE_LIMIT) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };
            let owned = if name == "staged.json" {
                serde_json::from_slice::<Staged>(&bytes).as_ref().ok() == Some(staged)
            } else {
                bytes == staged.version.as_bytes()
            };
            if owned {
                lock.directory.remove(name.as_ref(), STATE_LIMIT)?;
            }
        }
        Ok(())
    }

    /// Whether `path` is a non-symlink entry confined to a private staging directory.
    ///
    /// # Errors
    ///
    /// Returns the file system error when the entry or its directories cannot be checked.
    fn confined(&self, path: &Path) -> std::io::Result<bool> {
        if fs::symlink_metadata(path)?.is_symlink()
            || !fs::canonicalize(path)?.starts_with(fs::canonicalize(&self.config.staging_dir)?)
        {
            return Ok(false);
        }
        self.layout.private_parent(path, false)?;
        Ok(true)
    }

    /// Checks the staged copy again before it goes in. On Linux the AppImage
    /// against the signature kept beside it, under its asset name; on macOS
    /// the bundle against the requirement and the release.
    pub(super) fn verify_staged(&self, staged: &Staged) -> Result<(), UpdateError> {
        match self.config.target.platform() {
            Platform::Linux => {
                let name = self
                    .config
                    .app
                    .artifact_name(&staged.version, self.config.target);
                let parent = self.layout.private_parent(&staged.path, false)?;
                let signature = signature_beside(&staged.path);
                let leaf = signature
                    .file_name()
                    .ok_or(std::io::ErrorKind::InvalidInput)
                    .map_err(std::io::Error::from)?;
                let signature = String::from_utf8(parent.read(leaf, MAX_SIGNATURE_BYTES)?)
                    .map_err(|error| VerifyError::SignatureMalformed(error.to_string()))?;
                let leaf = staged
                    .path
                    .file_name()
                    .ok_or(std::io::ErrorKind::InvalidInput)
                    .map_err(std::io::Error::from)?;
                let mut artifact = parent.copy_file(leaf, MAX_ARTIFACT_BYTES)?;
                verify::verify_reader(
                    &mut artifact,
                    &signature,
                    &self.config.public_key,
                    &name,
                    &mut || ControlFlow::Continue(()),
                )
                .map_err(lift_verify)?;
                let executable = artifact.metadata()?.permissions().mode() & 0o111 != 0;
                if executable {
                    Ok(())
                } else {
                    Err(UpdateError::NothingStaged)
                }
            }
            Platform::Darwin => self.check_bundle(&staged.path, &staged.version),
        }
    }

    /// The bundle against the requirement (the configured one, or the running
    /// app's own designated requirement), and against the release: the running
    /// app's bundle identifier and the release's version.
    #[cfg(target_os = "macos")]
    fn check_bundle(&self, bundle: &Path, version: &str) -> Result<(), UpdateError> {
        let requirement = match &self.config.requirement {
            Some(requirement) => requirement.clone(),
            None => crate::mac::designated_requirement(&self.config.install_path)?,
        };
        crate::mac::check_requirement(bundle, &requirement)?;
        let identifier = crate::mac::info_value(&self.config.install_path, "CFBundleIdentifier")?;
        Ok(crate::mac::check_identity(bundle, &identifier, version)?)
    }

    /// A macOS bundle can only be checked on macOS.
    #[cfg(not(target_os = "macos"))]
    fn check_bundle(&self, _bundle: &Path, _version: &str) -> Result<(), UpdateError> {
        Err(UpdateError::Unsupported(self.config.target))
    }
}

/// The signature file kept beside a staged AppImage.
fn signature_beside(artifact: &Path) -> PathBuf {
    artifact.with_added_extension("minisig")
}

/// A verification error as the updater's: a cancel is [`UpdateError::Cancelled`].
fn lift_verify(error: VerifyError) -> UpdateError {
    match error {
        VerifyError::Cancelled => UpdateError::Cancelled,
        other => other.into(),
    }
}
