//! Installation identity, the staged check and the daemon's in-place relaunch.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ensemblr_base::update::{UpdateBlocked, UpdateState};

use super::exec::Launch;
use super::self_check::inspect_report;
use crate::install::Installed;
use crate::layout::{Layout, PrivateDir, STATE_LIMIT};
use crate::marker::Owner;
use crate::{App, Config, Platform, Staged, Target, UpdateError, Updater};

#[cfg(test)]
mod tests;

/// This process's packaged installation and instance.
#[derive(Debug)]
pub(super) struct Installation {
    pub(super) config: Config,
    pub(super) owner: Option<Owner>,
    extracted: bool,
}

#[derive(Debug)]
pub struct Relaunch {
    command: Launch,
    installed: Option<Installed>,
    restore_command: Option<Launch>,
    durability_failed: bool,
}

impl Relaunch {
    /// Replaces the current daemon. On exec failure only a matching, unclaimed
    /// transaction can roll back, after retaking the instance locks with `lock`.
    ///
    /// # Errors
    ///
    /// Returns the exec or rollback error if process replacement fails.
    pub fn run<L>(self, lock: impl FnOnce(&Path, &Path) -> io::Result<L>) -> io::Result<()> {
        self.run_with(lock, Launch::exec)
    }

    /// Runs the handoff with the caller's instance locks and exec operation.
    fn run_with<L>(
        self,
        take_locks: impl FnOnce(&Path, &Path) -> io::Result<L>,
        exec: impl Fn(&Launch) -> io::Error,
    ) -> io::Result<()> {
        if self.durability_failed {
            return Err(io::Error::other(
                "the application exchange was not made durable",
            ));
        }
        let failure = exec(&self.command);
        let Some(installed) = self.installed.filter(|installed| installed.marker.rollback) else {
            return Err(failure);
        };
        let owner = installed
            .marker
            .owner
            .as_ref()
            .ok_or_else(|| io::Error::other("missing update owner"))?;
        let locks = take_locks(&owner.socket, &owner.data)?;
        let lock = installed.layout.lock()?;
        if installed.marker.attempt.is_some() {
            return Err(failure);
        }
        let backup = self
            .restore_command
            .ok_or_else(|| io::Error::other("missing backup command"))?;
        let verified = installed
            .verify_backup(&lock, |_| {
                inspect_report(&backup.self_check(&lock.directory)?)
            })
            .map_err(io::Error::other)?;
        installed
            .rollback(&lock, &verified)
            .map_err(io::Error::other)?;
        drop((lock, locks));
        Err(exec(&self.command))
    }
}

impl Installation {
    /// Creates an installation for an explicit packaged copy.
    pub(super) fn new(config: Config, extracted: bool) -> Self {
        Self {
            config,
            owner: None,
            extracted,
        }
    }

    /// Discovers the path of the packaged installation.
    pub(super) fn discover(app: App, version: &str) -> Option<Self> {
        let target = Target::current()?;
        let (path, extracted) = discover_copy()?;
        let mut staging = std::ffi::OsString::from(".");
        staging.push(path.file_name()?);
        staging.push(".updates");
        let staging = path.with_file_name(staging);
        Some(Self::new(
            Config::new(app, version, target, &path, &staging),
            extracted,
        ))
    }

    /// Binds the installation to the canonical `data` directory and `socket`.
    pub(super) fn with_instance(mut self, data: &Path, socket: &Path) -> Self {
        self.owner =
            data.canonicalize()
                .ok()
                .zip(canonical_socket(socket))
                .map(|(data, socket)| Owner {
                    uid: rustix::process::geteuid().as_raw(),
                    data,
                    socket,
                });
        self
    }

    /// Whether the runtime unpacked the AppImage instead of mounting it.
    pub(super) const fn extracted(&self) -> bool {
        self.extracted
    }

    /// Opens a trusted staging directory and checks that any marker is complete.
    pub(super) fn staging_owned(&self) -> io::Result<PrivateDir> {
        let directory = Layout::new(&self.config.staging_dir, &self.config.install_path)
            .ok_or(io::ErrorKind::InvalidInput)?
            .private(false)?;
        let marker =
            crate::marker::decode(directory.read("pending-install".as_ref(), STATE_LIMIT))?;
        if marker.is_some_and(|marker| !marker.has_copy_evidence()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "incomplete update marker",
            ));
        }
        Ok(directory)
    }

    /// Checks the user's ability to create files in existing staging.
    pub(super) fn staging_writable(&self) -> io::Result<bool> {
        if !self.staging_exists() {
            return Ok(false);
        }
        self.staging_owned()?.temporary()?;
        Ok(true)
    }

    /// Whether this installation already has a staging folder.
    pub(super) fn staging_exists(&self) -> bool {
        self.config
            .staging_dir
            .symlink_metadata()
            .map_or_else(|error| error.kind() != io::ErrorKind::NotFound, |_| true)
    }

    /// Builds the updater for the discovered installation.
    pub(super) fn updater(&self) -> Result<Updater, UpdateError> {
        Updater::new(self.config.clone())
    }

    /// Reports a preflight block and the release asset the user can install.
    pub(super) fn blocked(&self, reason: UpdateBlocked, version: String) -> UpdateState {
        UpdateState::Blocked {
            reason,
            release_url: Some(self.release_url(&version)),
            version: Some(version),
        }
    }

    /// Returns the official installer link for `version`.
    pub(super) fn release_url(&self, version: &str) -> String {
        let config = &self.config;
        let asset = if config.target.platform() == Platform::Darwin {
            config.app.dmg_name(version, config.target)
        } else {
            config.app.artifact_name(version, config.target)
        };
        format!("https://github.com/ensemblr-hq/ensemblr/releases/download/v{version}/{asset}")
    }

    /// Runs the self-check for `staged` under the install lock and exchanges the copies.
    pub(super) fn install(
        &self,
        updater: &Updater,
        staged: &Staged,
        reopen: bool,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<Installed, UpdateError> {
        let owner = self.owner.clone().ok_or(UpdateError::RunningCopyChanged)?;
        updater.install_for(
            staged,
            owner,
            reopen,
            |path| self.inspect(path),
            permit_swap,
        )
    }

    /// Completes the same format-changing transaction after recovery of its original names.
    pub(super) fn finish_install(
        &self,
        updater: &Updater,
        installed: &Installed,
        live_reopen: Option<bool>,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<(), UpdateError> {
        updater.finish_install(
            installed,
            live_reopen,
            |path| self.inspect(path),
            permit_swap,
        )
    }

    /// Runs the same bounded, scrubbed self-check on each inspected copy.
    pub(super) fn inspect(&self, path: &Path) -> io::Result<crate::inspect::CopyReport> {
        let staging = self.staging_owned().map_err(super::exec::setup_error)?;
        let report = self.launch(path).self_check(&staging)?;
        inspect_report(&report)
    }

    /// Reads this instance's paused format-changing install without changing it.
    pub(super) fn pending_forward(
        &self,
        updater: &Updater,
    ) -> Result<Option<Installed>, UpdateError> {
        let Some(owner) = &self.owner else {
            return Ok(None);
        };
        if !self.staging_exists() {
            return Ok(None);
        }
        self.staging_owned()?;
        let lock = updater.layout.lock()?;
        Ok(
            Installed::owned(updater.layout.clone(), owner, &lock)?.filter(|installed| {
                !installed.marker.rollback
                    && installed.matches_backup(updater.layout.install_path())
            }),
        )
    }

    /// Returns an in-place handoff, optionally with an unclaimed install to recover.
    pub(super) fn relaunch(&self, installed: Option<Installed>) -> Relaunch {
        let restore_command = installed
            .as_ref()
            .map(|installed| self.launch(&installed.marker.incoming));
        Relaunch {
            command: self.launch(&self.config.install_path),
            installed,
            restore_command,
            durability_failed: false,
        }
    }

    /// Stops the old daemon without exec when its exchange could not be synced.
    pub(super) fn stop_after_failed_sync(&self) -> Relaunch {
        Relaunch {
            durability_failed: true,
            ..self.relaunch(None)
        }
    }

    /// Builds a daemon launch for the packaged copy at `path`.
    fn launch(&self, path: &Path) -> Launch {
        if self.config.target.platform() == Platform::Darwin {
            Launch::Binary(bundle_daemon(path, self.config.app))
        } else {
            Launch::Image(path.to_owned())
        }
    }

    /// Reopens the app from its installed path after a successful confirmation.
    pub(super) fn open_app(&self) {
        let path = &self.config.install_path;
        let mut command = if self.config.target.platform() == Platform::Darwin {
            let mut command = Command::new("/usr/bin/open");
            command.arg(path);
            command
        } else if std::env::var_os("INVOCATION_ID").is_some() {
            let mut command = Command::new("systemd-run");
            command
                .args([
                    "--user",
                    "--quiet",
                    "--collect",
                    "--expand-environment=no",
                    "--",
                ])
                .arg(path);
            command
        } else {
            Command::new(path)
        };
        ensemblr_base::appimage::scrub(&mut command);
        match command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                std::thread::spawn(move || reap_launcher(child));
            }
            Err(error) => tracing::warn!(%error, "couldn't reopen the updated application"),
        }
    }
}

/// Waits for the app launcher and logs an unsuccessful exit.
fn reap_launcher(mut child: std::process::Child) {
    match child.wait() {
        Ok(status) if status.success() => {}
        Ok(status) => tracing::warn!(%status, "the application launcher failed"),
        Err(error) => tracing::warn!(%error, "couldn't wait for the application launcher"),
    }
}

/// Canonicalizes the socket's parent without following or requiring a socket inode.
fn canonical_socket(socket: &Path) -> Option<PathBuf> {
    Some(
        socket
            .parent()?
            .canonicalize()
            .ok()?
            .join(socket.file_name()?),
    )
}

/// Returns the daemon executable in the macOS bundle at `bundle`.
fn bundle_daemon(bundle: &Path, app: App) -> PathBuf {
    bundle.join(format!("Contents/MacOS/{}-daemon", app.as_str()))
}

#[cfg(target_os = "linux")]
/// Takes the install path from the mounted AppImage's launcher.
fn discover_copy() -> Option<(PathBuf, bool)> {
    let appdir = std::env::var_os("APPDIR");
    if ensemblr_base::appimage::is_extracted(appdir.as_deref()) {
        return Some((PathBuf::from(appdir?), true));
    }
    let path = std::path::absolute(PathBuf::from(std::env::var_os("APPIMAGE")?)).ok()?;
    Some((path, false))
}

#[cfg(target_os = "macos")]
/// Resolves the bundle path used for launching installed copies.
fn discover_copy() -> Option<(PathBuf, bool)> {
    let executable = std::env::current_exe().ok()?;
    let bundle = executable.parent()?.parent()?.parent()?;
    if bundle.extension()? != "app" {
        return None;
    }
    Some((
        installed_bundle(bundle).unwrap_or_else(|| bundle.to_owned()),
        false,
    ))
}

#[cfg(target_os = "macos")]
/// Maps a daemon launched from an unpacked staging directory to its install path.
fn installed_bundle(bundle: &Path) -> Option<PathBuf> {
    let version = bundle.parent()?;
    let unpacked = version.parent()?;
    if unpacked.file_name()? != "unpacked" {
        return None;
    }
    let staging = unpacked.parent()?;
    let name = bundle.file_name()?;
    let mut expected = std::ffi::OsString::from(".");
    expected.push(name);
    expected.push(".updates");
    (staging.file_name()? == expected).then(|| staging.with_file_name(name))
}
