//! Installed paths, the watchdog and process relaunch.

use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;

use ensemblr_base::update::{UpdateBlocked, UpdateState};

use crate::{
    App, Config, Installed, Platform, Staged, Target, UpdateError, Updater, layout::Layout, marker,
    watchdog,
};

mod appimage;
mod environment;
mod holder;
mod host;
mod start;
mod supervise;
#[cfg(test)]
mod tests;

use holder::{Identity, POLL};
use host::{Host, System};
use start::{Service, Started};

const WATCHDOG: &str = "--update-watchdog";

/// Polls the old daemon waits for the watchdog to take its relaunch request:
/// five seconds.
const PICKUP_POLLS: u32 = 50;

/// Start number of a restored daemon; the candidate's starts count from one.
const RESTORE_START: u32 = 0;

/// An installed app and the per-installation staging folder alongside it.
#[derive(Debug)]
pub(super) struct Installation {
    pub(super) config: Config,
    appimage: Option<ImageMode>,
    socket: Option<PathBuf>,
    running_inode: Option<u64>,
    env: Vec<(OsString, OsString)>,
}

#[derive(Debug)]
enum ImageMode {
    Extracted,
    Fuse(appimage::AppImageOrigin),
}

/// The relaunch request the old daemon hands the armed watchdog.
#[derive(Debug, PartialEq, Eq)]
struct Handoff {
    request: PathBuf,
    id: String,
}

/// A restart command to run after the daemon releases its service socket.
#[derive(Debug, Default)]
pub struct Relaunch {
    service: Option<Service>,
    fallback: Vec<OsString>,
    env: Vec<(OsString, OsString)>,
    layout: Option<Layout>,
    socket: Option<PathBuf>,
    identity: Option<Identity>,
    transaction: Option<Box<marker::Marker>>,
}

impl Relaunch {
    /// Starts the installed daemon through its service manager or as a standalone process.
    ///
    /// # Errors
    ///
    /// Neither the service manager nor standalone launch could start the daemon.
    pub fn run(&self) -> io::Result<()> {
        self.run_with(&System)
    }

    /// Hands the start to a live watchdog, or starts the daemon from the
    /// settled install path when none takes it.
    fn run_with(&self, host: &dyn Host) -> io::Result<()> {
        if self.installed_holder(host) {
            return Ok(());
        }
        match self.awaiting_watchdog().and_then(|handoff| {
            handoff.map_or(Ok(false), |handoff| self.hand_to_watchdog(host, &handoff))
        }) {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(%error, "couldn't hand the restart to the watchdog; starting the installed daemon");
            }
        }
        if self.installed_holder(host) {
            return Ok(());
        }
        self.start(host, false, RESTORE_START).map(drop)
    }

    /// Checks the live holder against the version now at the install path,
    /// including a candidate that confirmed while this daemon was shutting down.
    fn installed_holder(&self, host: &dyn Host) -> bool {
        let (Some(socket), Some(identity)) = (&self.socket, &self.identity) else {
            return false;
        };
        let version = self
            .transaction
            .as_ref()
            .filter(|marker| marker.is_new_copy(&identity.install))
            .map_or(identity.old.as_str(), |marker| marker.version.as_str());
        let lock = holder::lock_path(socket);
        host.lock_identity(&lock).is_some_and(|held| {
            held.pid != host.pid()
                && held.version == version
                && host
                    .lock_holders(&lock)
                    .is_ok_and(|holders| holders.contains(&held.pid))
        })
    }

    /// Finds the watchdog waiting to launch the installed candidate. A restored copy can
    /// still have a marker if rollback could not write its history.
    fn awaiting_watchdog(&self) -> io::Result<Option<Handoff>> {
        let Some(layout) = &self.layout else {
            return Ok(None);
        };
        marker::read(&layout.marker())?
            .filter(|marker| marker.is_new_copy(layout.install_path()))
            .map(|marker| {
                Ok::<_, io::Error>(Handoff {
                    request: launch_request(layout.staging(), &marker.id)?,
                    id: marker.id,
                })
            })
            .transpose()
    }

    /// Writes the relaunch request for a watchdog that acknowledged the
    /// transaction and still runs, then waits for a separate launch acknowledgment.
    /// Returns false, with the request withdrawn, when the watchdog is gone or
    /// never claims it, so the caller can start the installed daemon. A claim
    /// that remains live after the acknowledgment wait retains restart ownership.
    fn hand_to_watchdog(&self, host: &dyn Host, handoff: &Handoff) -> io::Result<bool> {
        let Some(layout) = &self.layout else {
            return Ok(false);
        };
        if !watchdog::acknowledged(layout, &handoff.id)? {
            return Ok(false);
        }
        let receipt = File::create_new(&handoff.request)?;
        for _ in 0..PICKUP_POLLS {
            if receipt.metadata()?.len() != 0 {
                return Ok(true);
            }
            host.pause(POLL);
        }
        match std::fs::remove_file(&handoff.request) {
            Ok(()) => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        for _ in 0..PICKUP_POLLS {
            if receipt.metadata()?.len() != 0 || self.installed_holder(host) {
                return Ok(true);
            }
            match receipt.try_lock() {
                Ok(()) => return Ok(receipt.metadata()?.len() != 0),
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(error)) => return Err(error),
            }
            host.pause(POLL);
        }
        Ok(true)
    }

    /// Starts the installed daemon: through its service when it has one,
    /// otherwise on its own. `patient` is the watchdog, which may wait for the
    /// service manager; `attempt` numbers the start for its unit name.
    fn start(&self, host: &dyn Host, patient: bool, attempt: u32) -> io::Result<Started> {
        if let Some(service) = &self.service {
            match service.restart(host, patient) {
                Ok(()) => return Ok(Started::Managed(service.clone())),
                Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                    tracing::warn!(%error, "the managed restart is still unconfirmed");
                    service.observe_restart(host, self.socket.as_deref());
                    return Ok(Started::Managed(service.clone()));
                }
                Err(error) => return Err(error),
            }
        }
        let (program, args) = self
            .fallback
            .split_first()
            .ok_or_else(|| io::Error::other("no update restart command"))?;
        let env = self.env.clone();
        #[cfg(target_os = "linux")]
        let env = env
            .into_iter()
            .chain(
                marker::inode(Path::new(program))
                    .ok()
                    .map(|ino| ("ENSEMBLR_UPDATE_IMAGE_INODE".into(), ino.to_string().into())),
            )
            .collect::<Vec<_>>();
        start::start_daemon(host, &self.unit_name(host, attempt), program, args, &env)
    }

    /// The transient unit for start number `attempt`, one name per attempt.
    fn unit_name(&self, host: &dyn Host, attempt: u32) -> String {
        let app = self
            .identity
            .as_ref()
            .map_or("app", |identity| identity.app.as_str());
        format!("ensemblr-update-{app}-daemon-{}-{attempt}", host.pid())
    }

    /// Brings the old daemon back after a rollback: stops what was started,
    /// stops a candidate that a client started and still holds the instance
    /// lock, starts the restored daemon and waits until it serves.
    ///
    /// # Errors
    ///
    /// A holder that isn't the candidate, a candidate that won't let go, a
    /// daemon that won't start or one that never serves.
    fn restore(&self, host: &dyn Host, started: Option<Started>) -> io::Result<()> {
        if let Some(mut started) = started
            && let Err(error) = started.stop(host)
        {
            tracing::warn!(%error, "couldn't stop the candidate launch; checking the instance lock");
        }
        if let (Some(socket), Some(identity)) = (&self.socket, &self.identity)
            && holder::stop_candidate(host, identity, socket)?
        {
            return holder::await_serving(host, identity, socket);
        }
        let _restored = self.start(host, true, RESTORE_START)?;
        match (&self.socket, &self.identity) {
            (Some(socket), Some(identity)) => holder::await_serving(host, identity, socket),
            _ => Ok(()),
        }
    }
}

impl Installation {
    /// An installation without a daemon socket.
    pub(super) fn new(config: Config) -> Self {
        Self {
            config,
            appimage: None,
            socket: None,
            running_inode: None,
            env: Vec::new(),
        }
    }

    /// Records the socket whose `<socket>.lock` the daemon holds, so the
    /// watchdog and a rollback can tell who serves.
    pub(super) fn with_instance(
        mut self,
        socket: PathBuf,
        mut paths: Vec<(OsString, OsString)>,
    ) -> Self {
        let name = match self.config.app {
            App::Ensemblr => "ENSEMBLR_SOCKET",
            App::Concierge => "CONCIERGE_SOCKET",
        };
        paths.push((name.into(), socket.as_os_str().to_owned()));
        self.env = environment::capture(&System, self.config.app, paths);
        self.socket = Some(socket);
        self
    }

    /// Finds this build's enclosing bundle or its AppImage launch mode.
    pub(super) fn discover(app: App, version: &str) -> Option<Self> {
        let target = Target::current()?;
        if target.platform() == Platform::Linux {
            let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
            let launcher = std::env::var_os("APPIMAGE").map(PathBuf::from);
            return Self::from_appimage(app, version, target, appdir.as_deref(), launcher);
        }
        let bundle = running_bundle()?;
        let install = installed_bundle(&bundle).unwrap_or_else(|| bundle.clone());
        let mut installation = Self::from_path(app, version, target, &install)?;
        installation.running_inode = marker::inode(&bundle).ok();
        Some(installation)
    }

    /// Uses `appdir` for extraction detection or validates the original FUSE `launcher`.
    pub(super) fn from_appimage(
        app: App,
        version: &str,
        target: Target,
        appdir: Option<&Path>,
        launcher: Option<PathBuf>,
    ) -> Option<Self> {
        if appimage::is_extracted_appimage(appdir) {
            let mut installation = Self::from_path(app, version, target, appdir?)?;
            installation.appimage = Some(ImageMode::Extracted);
            return Some(installation);
        }
        let origin = appimage::AppImageOrigin::open(launcher?).ok()?;
        let mut installation = Self::from_path(app, version, target, &origin.install)?;
        installation.running_inode = std::env::var("ENSEMBLR_UPDATE_IMAGE_INODE")
            .ok()
            .and_then(|inode| inode.parse().ok());
        installation.appimage = Some(ImageMode::Fuse(origin));
        Some(installation)
    }

    /// Stores the install and staging paths for `app` and `target`.
    fn from_path(app: App, version: &str, target: Target, install_path: &Path) -> Option<Self> {
        let mut staging_name = OsString::from(".");
        staging_name.push(install_path.file_name()?);
        staging_name.push(".updates");
        let staging = install_path.with_file_name(staging_name);
        Some(Self::new(Config::new(
            app,
            version,
            target,
            install_path,
            &staging,
        )))
    }

    /// Whether this copy can check the feed but cannot update itself.
    pub(super) const fn extracted(&self) -> bool {
        matches!(self.appimage, Some(ImageMode::Extracted))
    }

    /// Checks the original FUSE launcher before using any staging or install path.
    pub(super) fn verify_origin(&self) -> io::Result<()> {
        if let Some(ImageMode::Fuse(origin)) = &self.appimage {
            origin.verify()?;
        }
        Ok(())
    }

    /// Whether this installation has a staging directory to recover.
    pub(super) fn staging_exists(&self) -> bool {
        self.config.staging_dir.exists()
    }

    /// Checks ownership and writability before startup reads or changes a transaction.
    /// Returns false when staging does not exist.
    pub(super) fn staging_writable(&self) -> io::Result<bool> {
        use std::os::unix::fs::MetadataExt as _;
        let staging = &self.config.staging_dir;
        let metadata = match std::fs::symlink_metadata(staging) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        if !metadata.is_dir() || metadata.uid() != rustix::process::geteuid().as_raw() {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        tempfile::Builder::new()
            .prefix(".startup-")
            .tempfile_in(staging)?;
        Ok(true)
    }

    /// Whether a readable marker requires recovery or confirmation before serving.
    pub(super) fn swap_in_progress(&self) -> bool {
        Layout::new(&self.config.staging_dir, &self.config.install_path).is_some_and(|layout| {
            marker::read(&layout.marker()).is_ok_and(|current| {
                current.is_some_and(|marker| {
                    marker.is_new_copy(layout.install_path()) || !layout.install_path().exists()
                })
            })
        })
    }

    /// Opens an updater for this installation.
    pub(super) fn updater(&self) -> Result<Updater, UpdateError> {
        self.verify_origin()?;
        Updater::new(self.config.clone())
    }

    /// Presents the preflight or swap block with an official release asset link.
    pub(super) fn blocked(&self, reason: UpdateBlocked, version: String) -> UpdateState {
        let config = &self.config;
        let asset = if config.target.platform() == Platform::Darwin {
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

    /// The service manager's job for this daemon, only when this very process
    /// is what the job runs from this installation.
    fn service(&self, host: &dyn Host) -> Option<Service> {
        let config = &self.config;
        let service = Service::of(config.app);
        service
            .runs_this_process(host, &bundle_daemon(config.app, &config.install_path))
            .then_some(service)
    }

    /// Arms the install, starts the original daemon in watchdog mode, then
    /// commits the swap unless `permit_swap` refuses it at the last moment.
    pub(super) fn install(
        &self,
        updater: &Updater,
        staged: &Staged,
        permit_swap: impl FnOnce() -> bool,
    ) -> Result<Installed, UpdateError> {
        self.verify_origin()?;
        let pending = updater.begin_install(staged, Vec::new())?;
        if let Err(error) = self.spawn_watchdog(
            pending.watchdog_args(),
            &staged.version,
            &self.config.current_version,
        ) {
            if let Err(abort) = pending.abort() {
                tracing::warn!(%abort, "couldn't disarm the update watchdog");
            }
            return Err(error);
        }
        pending.commit_if(|| self.verify_origin().is_ok() && permit_swap())
    }

    /// Starts a watchdog for either a newly armed swap or a candidate startup retry.
    pub(super) fn spawn_watchdog(
        &self,
        args: &watchdog::WatchdogArgs,
        candidate: &str,
        old: &str,
    ) -> Result<(), UpdateError> {
        let config = &self.config;
        let launcher = match &self.appimage {
            Some(ImageMode::Extracted) => return Err(UpdateError::NothingStaged),
            Some(ImageMode::Fuse(origin)) => origin.verify()?,
            None => &config.install_path,
        };
        let (program, mut leading) = watchdog_program(config.app, launcher);
        leading.extend([
            OsString::from(config.app.as_str()),
            OsString::from(if self.service(&System).is_some() {
                "managed"
            } else {
                "standalone"
            }),
            self.socket
                .clone()
                .map_or_else(OsString::new, PathBuf::into_os_string),
            OsString::from(candidate),
            OsString::from(old),
        ]);
        environment::write(&mut leading, &self.env);
        watchdog::spawn(&program, &leading, args).map_err(io::Error::other)?;
        Ok(())
    }

    /// Checks whether the running copy was displaced by a swap or a rollback.
    pub(super) fn stale_image(&self) -> bool {
        self.running_inode.is_some_and(|inode| {
            marker::inode(&self.config.install_path).is_ok_and(|current| inode != current)
        })
    }

    /// Builds managed and standalone restart commands for the current install.
    pub(super) fn relaunch(&self) -> Relaunch {
        let config = &self.config;
        let layout = Layout::new(&config.staging_dir, &config.install_path);
        let transaction = layout.as_ref().and_then(|layout| {
            marker::read(&layout.marker()).unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read the transaction before relaunch");
                None
            })
        });
        Relaunch {
            transaction: transaction.map(Box::new),
            service: self.socket.as_ref().and_then(|_| self.service(&System)),
            fallback: standalone(config.app, &config.install_path),
            env: self.env.clone(),
            layout,
            socket: self.socket.clone(),
            identity: Some(Identity {
                app: config.app,
                install: config.install_path.clone(),
                candidate: String::new(),
                old: config.current_version.clone(),
            }),
        }
    }

    /// Reopens the installed UI after the new daemon confirms.
    pub(super) fn open_app(&self) {
        if let Err(error) = self.verify_origin() {
            tracing::warn!(%error, "couldn't reopen the original AppImage");
            return;
        }
        let path = self.config.install_path.as_os_str().to_owned();
        let opened = if cfg!(target_os = "macos") {
            let mut args = Vec::new();
            for (name, value) in &self.env {
                let mut setting = name.clone();
                setting.push("=");
                setting.push(value);
                args.extend(["--env".into(), setting]);
            }
            args.push(path);
            detached(&OsString::from("/usr/bin/open"), &args)
        } else {
            open_linux(&System, self.config.app, &path, &self.env)
        };
        if let Err(error) = opened {
            tracing::warn!(%error, "couldn't reopen the updated application");
        }
    }
}

/// Opens the AppImage in a transient user unit of its own under systemd, so
/// stopping or restarting the daemon's unit doesn't close the window.
/// Outside systemd it starts the app directly.
fn open_linux(
    host: &dyn Host,
    app: App,
    path: &OsString,
    env: &[(OsString, OsString)],
) -> io::Result<()> {
    let unit = format!(
        "ensemblr-update-{}-open-{}-{}",
        app.as_str(),
        host.pid(),
        marker::now_secs()
    );
    if start::open_in_unit(host, &unit, path, env)? {
        return Ok(());
    }
    start::isolated(path, &[])
        .envs(env.iter().cloned())
        .spawn()
        .map(drop)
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
    let socket = args
        .next()
        .filter(|socket| !socket.is_empty())
        .map(PathBuf::from);
    let candidate = watchdog_version(args.next(), "candidate")?;
    let old = args
        .next()
        .and_then(|version| version.into_string().ok())
        .ok_or_else(|| io::Error::other("missing watchdog current version"))?;
    let env = environment::read(app, &mut args)?;
    let native: Vec<_> = args.collect();
    let parsed = watchdog::WatchdogArgs::parse(native.clone())?;
    let request = launch_request(&parsed.staging, &parsed.id)?;
    let relaunch = Relaunch {
        transaction: None,
        service: managed.then(|| Service::of(app)),
        fallback: standalone(app, &parsed.install_path),
        env,
        layout: None,
        socket,
        identity: Some(Identity {
            app,
            install: parsed.install_path.clone(),
            candidate,
            old,
        }),
    };
    let (settled, outcome) = mpsc::channel();
    let supervisor = std::thread::Builder::new()
        .name("update-relaunch".into())
        .spawn(move || supervise::run(&relaunch, &System, &request, &outcome))?;
    let result = watchdog::run(native);
    let _sent = settled.send(result.as_ref().ok().copied());
    let launch_result = supervisor
        .join()
        .map_err(|_| io::Error::other("update relaunch worker failed"))?;
    result?;
    launch_result.map_err(Into::into)
}

/// Reads a version argument of the hidden watchdog mode.
fn watchdog_version(arg: Option<OsString>, which: &str) -> io::Result<String> {
    arg.and_then(|version| version.into_string().ok())
        .filter(|version| !version.is_empty())
        .ok_or_else(|| io::Error::other(format!("missing watchdog {which} version")))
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

/// Linux apps have no macOS bundle.
#[cfg(not(target_os = "macos"))]
const fn running_bundle() -> Option<PathBuf> {
    None
}

/// Returns the bundle containing the daemon executable.
#[cfg(target_os = "macos")]
fn running_bundle() -> Option<PathBuf> {
    let executable = host::running_executable().or_else(|| std::env::current_exe().ok())?;
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then(|| bundle.to_owned())
}

/// Finds the original install path of a bundle displaced by an exchange.
fn installed_bundle(bundle: &Path) -> Option<PathBuf> {
    let holding = bundle.parent()?;
    let staging = match holding.file_name()?.to_str()? {
        "backup" | "failed" => holding.parent()?,
        _ => {
            let unpacked = holding.parent()?;
            (unpacked.file_name()? == "unpacked").then_some(unpacked.parent()?)?
        }
    };
    let name = bundle.file_name()?;
    let mut expected = OsString::from(".");
    expected.push(name);
    expected.push(".updates");
    (staging.file_name()? == expected).then(|| staging.with_file_name(name))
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
    start::isolated(program, args).spawn().map(drop)
}
