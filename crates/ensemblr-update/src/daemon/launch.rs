//! Installed paths, the watchdog and process relaunch.

use std::ffi::OsString;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use ensemblr_base::update::{UpdateBlocked, UpdateState};

use super::PairGate;

use crate::{
    App, Config, Installed, Outcome, Staged, Target, UpdateError, Updater, layout::Layout, marker,
    watchdog,
};

const WATCHDOG: &str = "--update-watchdog";

/// An installed app and the per-installation staging folder alongside it.
#[derive(Debug)]
pub(super) struct Installation {
    pub(super) config: Config,
}

/// A restart command to run after the daemon releases its service socket.
#[derive(Debug, Default)]
pub struct Relaunch {
    command: Vec<OsString>,
    fallback: Vec<OsString>,
    layout: Option<Layout>,
}

impl Relaunch {
    /// Starts the installed daemon through its service manager or as a standalone process.
    ///
    /// # Errors
    ///
    /// Neither the service manager nor standalone launch could start the daemon.
    pub fn run(&self) -> io::Result<()> {
        if let Some(request) = self.awaiting_watchdog()? {
            return marker::write_atomic(&request, b"restart");
        }
        self.start().map(drop)
    }

    /// Finds the watchdog waiting to launch the installed candidate. A restored copy can
    /// still have a marker if rollback could not write its history.
    fn awaiting_watchdog(&self) -> io::Result<Option<PathBuf>> {
        let Some(layout) = &self.layout else {
            return Ok(None);
        };
        marker::read(&layout.marker())?
            .filter(|marker| marker.is_new_copy(layout.install_path()))
            .map(|marker| launch_request(layout.staging(), &marker.id))
            .transpose()
    }

    /// Starts the installed daemon and returns a tracked child for a standalone launch.
    fn start(&self) -> io::Result<Option<Child>> {
        if !self.command.is_empty() && crate::transaction::run_restart(&self.command) {
            return Ok(None);
        }
        let (program, args) = self
            .fallback
            .split_first()
            .ok_or_else(|| io::Error::other("no update restart command"))?;
        isolated(program, args)
            .env("ENSEMBLR_UPDATE_SUPERVISED", "1")
            .spawn()
            .map(Some)
    }
}

impl Installation {
    /// Finds this build's enclosing bundle or outer AppImage, never the mounted binary on Linux.
    pub(super) fn discover(app: App, version: &str) -> Option<Self> {
        let target = Target::current()?;
        let install_path = running_install()?;
        let mut staging_name = OsString::from(".");
        staging_name.push(install_path.file_name()?);
        staging_name.push(".updates");
        let staging = install_path.with_file_name(staging_name);
        Some(Self {
            config: Config::new(app, version, target, &install_path, &staging),
        })
    }

    /// Whether this installation has a staging directory to recover.
    pub(super) fn staging_exists(&self) -> bool {
        self.config.staging_dir.exists()
    }

    /// Reads the local interlock for confirmation and deferred installation.
    pub(super) fn pair_gate(&self) -> Result<Option<PairGate>, UpdateError> {
        Ok(PairGate::load(&self.config.staging_dir)?)
    }

    /// Returns the app and version of this running daemon.
    pub(super) fn app_version(&self) -> (App, &str) {
        (self.config.app, &self.config.current_version)
    }

    /// Persists the pair interlock before arming the updater, or removes an old interlock.
    pub(super) fn set_pair_gate(&self, gate: Option<&PairGate>) -> Result<(), UpdateError> {
        let path = PairGate::path(&self.config.staging_dir);
        if let Some(gate) = gate {
            marker::write_atomic(&path, &serde_json::to_vec(gate)?)?;
        } else if let Err(error) = std::fs::remove_file(path)
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(error.into());
        }
        Ok(())
    }

    /// Opens an updater for this installation.
    pub(super) fn updater(&self) -> Result<Updater, UpdateError> {
        Updater::new(self.config.clone())
    }

    /// Presents the preflight or swap block with an official release asset link.
    pub(super) fn blocked(&self, reason: UpdateBlocked, version: String) -> UpdateState {
        let config = &self.config;
        let asset = if cfg!(target_os = "macos") {
            config.app.dmg_name(&version, config.target)
        } else {
            config.app.artifact_name(&version, config.target)
        };
        UpdateState::Blocked {
            reason,
            release_url: Some(format!(
                "https://github.com/ensemblr-hq/ensemblr/releases/download/v{version}/{asset}"
            )),
            version: Some(version),
        }
    }

    /// Arms the install, starts the original daemon in watchdog mode, then commits the swap.
    pub(super) fn install(
        &self,
        updater: &Updater,
        staged: &Staged,
    ) -> Result<Installed, UpdateError> {
        let config = &self.config;
        let (program, mut leading) = watchdog_program(config.app, &config.install_path);
        leading.extend([
            OsString::from(config.app.as_str()),
            OsString::from(if service_command(config.app).is_empty() {
                "standalone"
            } else {
                "managed"
            }),
        ]);
        let pending = updater.begin_install(staged, Vec::new())?;
        if let Err(error) = watchdog::spawn(&program, &leading, pending.watchdog_args()) {
            if let Err(abort) = pending.abort() {
                tracing::warn!(%abort, "couldn't disarm the update watchdog");
            }
            return Err(io::Error::other(error).into());
        }
        pending.commit()
    }

    /// Builds managed and standalone restart commands for the current install.
    pub(super) fn relaunch(&self) -> Relaunch {
        let config = &self.config;
        Relaunch {
            command: service_command(config.app),
            fallback: standalone(config.app, &config.install_path),
            layout: Layout::new(&config.staging_dir, &config.install_path),
        }
    }

    /// Reopens the installed UI after the new daemon confirms.
    pub(super) fn open_app(&self) {
        let path = self.config.install_path.as_os_str().to_owned();
        let opened = if cfg!(target_os = "macos") {
            detached(&OsString::from("/usr/bin/open"), &[path])
        } else {
            detached(&path, &[])
        };
        if let Err(error) = opened {
            tracing::warn!(%error, "couldn't reopen the updated application");
        }
    }
}

/// Dispatches the hidden watchdog mode with native argument bytes.
#[must_use]
pub fn watchdog_entry() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(WATCHDOG.as_ref()) {
        return None;
    }
    Some(match supervise_watchdog(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("update watchdog: {error}");
            ExitCode::FAILURE
        }
    })
}

/// Runs the watchdog and owns the service relaunch or standalone child until the transaction settles.
fn supervise_watchdog(
    mut args: impl Iterator<Item = OsString>,
) -> Result<(), Box<dyn std::error::Error>> {
    let app = match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("ensemblr") => App::Ensemblr,
        Some("concierge") => App::Concierge,
        _ => return Err(io::Error::other("missing watchdog app").into()),
    };
    let managed = match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("managed") => true,
        Some("standalone") => false,
        _ => return Err(io::Error::other("missing watchdog service mode").into()),
    };
    let native: Vec<_> = args.collect();
    let parsed = watchdog::WatchdogArgs::parse(native.clone())?;
    let request = launch_request(&parsed.staging, &parsed.id)?;
    let relaunch = Relaunch {
        command: if managed {
            managed_command(app)
        } else {
            Vec::new()
        },
        fallback: standalone(app, &parsed.install_path),
        layout: None,
    };
    let (settled, outcome) = mpsc::channel();
    let supervisor = std::thread::Builder::new()
        .name("update-relaunch".into())
        .spawn(move || supervise(&relaunch, &request, &outcome))?;
    let result = watchdog::run(native);
    let _sent = settled.send(result.as_ref().ok().copied());
    let launch_result = supervisor
        .join()
        .map_err(|_| io::Error::other("update relaunch worker failed"))?;
    result?;
    launch_result.map_err(Into::into)
}

/// Starts the replacement after the old daemon releases its socket, retaining a standalone child
/// until confirmation so rollback can stop it before relaunching the restored daemon.
fn supervise(
    relaunch: &Relaunch,
    request: &Path,
    settled: &Receiver<Option<Outcome>>,
) -> io::Result<()> {
    let mut launched = false;
    let mut child = None;
    let outcome = loop {
        match settled.recv_timeout(Duration::from_millis(100)) {
            Ok(outcome) => break outcome,
            Err(RecvTimeoutError::Disconnected) => break None,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if !launched && request.exists() {
            launched = true;
            if let Err(error) = std::fs::remove_file(request) {
                tracing::warn!(%error, "couldn't remove the watchdog's relaunch signal");
            }
            match relaunch.start() {
                Ok(started) => child = started,
                Err(error) => {
                    tracing::warn!(%error, "couldn't start the replacement daemon; awaiting rollback");
                }
            }
        }
    };
    if matches!(outcome, Some(Outcome::RolledBack { .. })) {
        if let Some(mut child) = child {
            stop_standalone(&mut child)?;
        }
        let _restored = relaunch.start()?;
    }
    Ok(())
}

/// Gives the exact standalone child a chance to release its socket, then reaps its process group.
fn stop_standalone(child: &mut Child) -> io::Result<()> {
    let group = i32::try_from(child.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw);
    let Some(group) = group else {
        return Err(io::Error::other("invalid standalone process group"));
    };
    let _stopping = rustix::process::kill_process_group(group, rustix::process::Signal::TERM);
    for _ in 0..40 {
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _killed = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    child.wait().map(drop)
}

/// The old daemon's relaunch signal, named for the armed watchdog.
fn launch_request(staging: &Path, id: &str) -> io::Result<PathBuf> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid update transaction id",
        ));
    }
    Ok(staging.join(format!("restart-{id}")))
}

/// Returns the physical path of the AppImage file the runtime mounted.
#[cfg(target_os = "linux")]
fn running_install() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("APPIMAGE")?);
    path.is_absolute()
        .then(|| path.canonicalize().ok())
        .flatten()
}

/// Returns the bundle containing the daemon executable.
#[cfg(target_os = "macos")]
fn running_install() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then(|| bundle.to_owned())
}

/// Runs the original daemon before the swap, using the outer file on AppImage.
fn watchdog_program(app: App, install: &Path) -> (PathBuf, Vec<OsString>) {
    if cfg!(target_os = "macos") {
        (bundle_daemon(app, install), vec![WATCHDOG.into()])
    } else {
        (install.to_owned(), vec!["daemon".into(), WATCHDOG.into()])
    }
}

/// The bundled daemon under the installed app's Contents directory.
fn bundle_daemon(app: App, bundle: &Path) -> PathBuf {
    bundle.join(format!("Contents/MacOS/{}-daemon", app.as_str()))
}

/// Uses the service manager only for the daemon's own Linux unit, or on macOS with a direct fallback.
fn service_command(app: App) -> Vec<OsString> {
    if owns_service(app) {
        managed_command(app)
    } else {
        Vec::new()
    }
}

/// Checks that this daemon belongs to the packaged user unit, including when launched by AppRun.
#[cfg(target_os = "linux")]
fn owns_service(app: App) -> bool {
    let name = format!("{}-daemon.service", app.as_str());
    std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|text| {
        text.lines()
            .any(|line| line.rsplit('/').next() == Some(name.as_str()))
    })
}

/// Launchd may start the app's GUI agent; a missing agent falls back to direct launch.
#[cfg(target_os = "macos")]
const fn owns_service(_app: App) -> bool {
    true
}

/// Restarts the packaged systemd user unit outside its own cgroup.
#[cfg(target_os = "linux")]
fn managed_command(app: App) -> Vec<OsString> {
    vec![
        "systemctl".into(),
        "--user".into(),
        "--no-block".into(),
        "restart".into(),
        format!("{}-daemon.service", app.as_str()).into(),
    ]
}

/// The installed launchd GUI agent for this app and user.
#[cfg(target_os = "macos")]
fn managed_command(app: App) -> Vec<OsString> {
    let id = match app {
        App::Ensemblr => "dev.ensemblr.app.daemon",
        App::Concierge => "dev.ensemblr.concierge.daemon",
    };
    let uid = rustix::process::getuid().as_raw();
    vec![
        "/bin/launchctl".into(),
        "kickstart".into(),
        "-k".into(),
        format!("gui/{uid}/{id}").into(),
    ]
}

/// The installed AppImage's daemon entry point.
#[cfg(target_os = "linux")]
fn standalone(_app: App, install_path: &Path) -> Vec<OsString> {
    vec![install_path.as_os_str().into(), "daemon".into()]
}

/// The installed bundle's daemon executable.
#[cfg(target_os = "macos")]
fn standalone(app: App, install_path: &Path) -> Vec<OsString> {
    vec![bundle_daemon(app, install_path).into_os_string()]
}

/// Starts `program` with `args` independently of this daemon.
fn detached(program: &OsString, args: &[OsString]) -> io::Result<()> {
    isolated(program, args).spawn().map(drop)
}

/// Creates an independent launch command without an inherited AppImage mount path.
fn isolated(program: &OsString, args: &[OsString]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .env_remove("APPDIR")
        .env_remove("APPIMAGE")
        .env_remove("OWD")
        .env_remove("ENSEMBLR_UPDATE_SUPERVISED")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restored_copy_does_not_wait_for_an_old_watchdog() {
        let dir = tempfile::tempdir().unwrap();
        let installed = dir.path().join("installed");
        let incoming = dir.path().join("candidate");
        std::fs::write(&installed, "original").unwrap();
        std::fs::write(&incoming, "candidate").unwrap();
        let layout = Layout::new(dir.path(), &installed).unwrap();
        let marker = marker::Marker::new("0.3.1", &incoming).unwrap();
        marker::arm(&layout.marker(), &marker).unwrap();
        let relaunch = Relaunch {
            layout: Some(layout),
            ..Relaunch::default()
        };
        assert_eq!(relaunch.awaiting_watchdog().unwrap(), None);
    }
}
