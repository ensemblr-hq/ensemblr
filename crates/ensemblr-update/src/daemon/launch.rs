//! Installation identity, the staged check and the daemon's in-place relaunch.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ensemblr_base::update::{UpdateBlocked, UpdateState};

use super::exec::Launch;
use super::self_check::inspect_report;
use crate::install::Installed;
use crate::layout::{Layout, PrivateDir, STATE_LIMIT};
use crate::marker::{DesktopProcess, Owner, Reopen};
use crate::{App, Config, Platform, Staged, Target, UpdateError, Updater};

#[cfg(test)]
mod tests;

/// Maximum time allowed for the requesting desktop to quit after acceptance.
const DESKTOP_QUIT_LIMIT: Duration = Duration::from_secs(10);
/// Spacing between checks of the requesting desktop's process identity.
const DESKTOP_POLL: Duration = Duration::from_millis(100);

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
    unsettled: bool,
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
        if self.unsettled {
            return Err(io::Error::other(
                "the application exchange could not be synced or verified",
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
            .verify_backup(&lock, |_| inspect_report(&backup.self_check()?))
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
        reopen: impl Into<Reopen>,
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
        live_reopen: Option<Reopen>,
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
        let report = self.launch(path).self_check()?;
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
        let Some(installed) = Installed::owned(updater.layout.clone(), owner, &lock)?
            .filter(|installed| !installed.marker.rollback)
        else {
            return Ok(None);
        };
        Ok(installed
            .matches_backup(updater.layout.install_path())?
            .then_some(installed))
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
            unsettled: false,
        }
    }

    /// Stops the old daemon without exec when its exchange could not be synced
    /// or verified.
    pub(super) fn stop_unsettled(&self) -> Relaunch {
        Relaunch {
            unsettled: true,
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

    /// Reopens the installed app after confirmation and the requesting `desktop`'s quit.
    pub(super) fn open_app(&self, desktop: Option<DesktopProcess>) {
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
        let launch = std::thread::Builder::new()
            .name("update-reopen".into())
            .spawn(move || {
                let start = Instant::now();
                wait_for_desktop(
                    desktop,
                    process_started,
                    || start.elapsed(),
                    std::thread::sleep,
                );
                match command
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    Ok(child) => reap_launcher(child),
                    Err(error) => tracing::warn!(%error, "couldn't reopen the updated application"),
                }
            });
        if let Err(error) = launch {
            tracing::warn!(%error, "couldn't start the application reopen task");
        }
    }
}

/// Waits for the requesting `desktop` using the process probe, clock and sleep supplied by the caller.
fn wait_for_desktop(
    desktop: Option<DesktopProcess>,
    started: impl Fn(i32) -> Option<u64>,
    elapsed: impl Fn() -> Duration,
    mut pause: impl FnMut(Duration),
) {
    if let Some(desktop) = desktop {
        desktop.wait_until_exit(DESKTOP_QUIT_LIMIT, started, elapsed, pause);
    } else {
        pause(DESKTOP_QUIT_LIMIT);
    }
}

impl DesktopProcess {
    /// Captures the start identity of the local desktop with the kernel-supplied `pid`.
    #[must_use]
    pub fn capture(pid: i32) -> Option<Self> {
        Some(Self {
            pid,
            started: process_started(pid)?,
        })
    }

    /// Waits for this identity to disappear or for `elapsed` to reach `limit`.
    /// `started` probes a PID and `pause` waits between probes.
    fn wait_until_exit(
        self,
        limit: Duration,
        started: impl Fn(i32) -> Option<u64>,
        elapsed: impl Fn() -> Duration,
        mut pause: impl FnMut(Duration),
    ) {
        while started(self.pid) == Some(self.started) {
            let left = limit.saturating_sub(elapsed());
            if left.is_zero() {
                break;
            }
            pause(left.min(DESKTOP_POLL));
        }
    }
}

/// Reads the Linux process `pid`'s start ticks if it has not exited.
#[cfg(target_os = "linux")]
fn process_started(pid: i32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace();
    if matches!(fields.next()?, "Z" | "X") {
        return None;
    }
    fields.nth(18)?.parse().ok()
}

/// Reads a macOS process `pid`'s start time in microseconds if it has not exited.
#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "libproc exposes a microsecond process start time"
)]
fn process_started(pid: i32) -> Option<u64> {
    use std::mem::{MaybeUninit, size_of};
    let size = i32::try_from(size_of::<libc::proc_bsdinfo>()).ok()?;
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::uninit();
    // SAFETY: libproc receives a writable BSD info buffer of the supplied size.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if written != size {
        return None;
    }
    // SAFETY: libproc reported that it initialized the entire BSD info buffer.
    let info = unsafe { info.assume_init() };
    if info.pbi_status == libc::SZOMB {
        return None;
    }
    info.pbi_start_tvsec
        .checked_mul(1_000_000)?
        .checked_add(info.pbi_start_tvusec)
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
    Some((appimage_path()?, false))
}

#[cfg(target_os = "linux")]
/// Returns the absolute path of the original AppImage file named by its runtime.
#[must_use]
pub fn appimage_path() -> Option<PathBuf> {
    let image = std::env::var_os("APPIMAGE").filter(|image| !image.is_empty())?;
    std::path::absolute(PathBuf::from(image)).ok()
}

#[cfg(target_os = "macos")]
/// Resolves the bundle path used for launching installed copies.
fn discover_copy() -> Option<(PathBuf, bool)> {
    let executable = std::env::current_exe().ok()?;
    let executable = resolved_macos_executable(&executable)?;
    let bundle = executable.parent()?.parent()?.parent()?;
    if bundle.extension()? != "app" {
        return None;
    }
    Some((
        installed_bundle(bundle).unwrap_or_else(|| bundle.to_owned()),
        false,
    ))
}

/// Keeps an absolute `executable` path or asks the kernel where it mapped a
/// bundle-relative launch. `ServiceManagement` can start the daemon with a
/// bundle-relative program while the process's working directory is `/`.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "libproc exposes the mapped executable path")]
fn resolved_macos_executable(executable: &Path) -> Option<PathBuf> {
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt as _;

    if executable.is_absolute() {
        return Some(executable.to_owned());
    }

    let mut buffer = [0; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let size = u32::try_from(buffer.len()).ok()?;
    let pid = i32::try_from(std::process::id()).ok()?;
    // SAFETY: libproc receives a writable buffer of the supplied size.
    let written = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), size) };
    if written <= 0 {
        return None;
    }
    let path = PathBuf::from(OsStr::from_bytes(
        CStr::from_bytes_until_nul(&buffer).ok()?.to_bytes(),
    ));
    path.is_absolute().then_some(path)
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
