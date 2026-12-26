//! Starting the daemon when no socket answers (phase 4 plan §4.3).
//!
//! A client in the macOS app bundle starts its channel's launchd agent, and
//! an installed build on Linux its channel's systemd user unit when there is
//! one, so the daemon belongs to the system, runs with what the job sets and
//! survives the client. An unbundled developer build, a Linux install with no
//! unit and a client whose places a variable moved spawn the daemon
//! with its standard streams on `/dev/null`, and with this process's
//! environment minus every `ENSEMBLR_*` variable but the overrides `ProductEnvironment` names
//! (ADR 0106, ADR 0218): Ensemblr 0.2 sets them in every terminal, its control token
//! among them. A daemon program outside an AppImage's mount takes no
//! arguments. Inside one it starts through the AppImage file with the
//! `daemon` argument, so it mounts or unpacks a copy of its own, and an
//! image running unpacked (as identified by `APPDIR`) unpacks it into a fresh private folder
//! for each start. The daemon calls `setsid` itself, so it outlives the
//! client. Two clients racing start two daemons in separate folders. The
//! one that loses the socket exits 0, and both
//! clients connect to the winner. A service manager's job starts only once
//! however many clients ask.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::{Duration, SystemTime};

use ensemblr_core::env::{is_inherited_ensemblr, is_ours};
use ensemblr_core::paths::{Isolation, Places, forbidden};
use ensemblr_core::product::{Product, keyring_service};
use ensemblr_protocol::places as local_places;
use ensemblr_protocol::start::{StartRefusal, read_refusal};
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep};

use crate::client::Client;
use crate::error::ClientError;

/// The daemon's program name.
const DAEMON: &str = "ensemblr-daemon";

/// How long a client waits for a daemon it started to answer. ADR 0108's
/// steady-state budget is 200 ms; this ceiling also leaves room for a
/// packaged binary's first signature check or Rosetta translation.
const START_PATIENCE: Duration = Duration::from_secs(10);

/// How often it tries to connect meanwhile.
const START_RETRY: Duration = Duration::from_millis(20);

/// The daemon's program: `ensemblr-daemon` beside this process's own
/// executable. Only release builds fall back to `ensemblr-daemon` on `PATH`.
#[must_use]
pub fn daemon_program() -> PathBuf {
    let sibling = std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(DAEMON));
    if !Product::built().is_release_build() {
        return sibling.unwrap_or_else(|| PathBuf::from(".").join(DAEMON));
    }
    sibling
        .filter(|program| program.is_file())
        .unwrap_or_else(|| PathBuf::from(DAEMON))
}

/// Connects to the daemon at `places.socket`, starting `daemon` first when
/// nothing is there to answer. The daemon is told `places` through its
/// `ENSEMBLR_*` variables, so it listens where this client looks.
///
/// A daemon that exits successfully lost the socket race. A launchd or
/// systemd daemon reports a refusal through its refusal file. If the service
/// manager holds back a repeatedly failing daemon, its last refusal explains
/// the timeout. An installed job that can't start is reported, never replaced
/// by a daemon of this client's own.
///
/// # Errors
///
/// The errors of [`Client::connect`], and [`ClientError::Spawn`],
/// [`ClientError::DaemonFailed`], [`ClientError::Service`] or
/// [`ClientError::NotReady`] when the daemon couldn't be started.
pub async fn connect_or_start(
    places: &Places,
    name: &str,
    daemon: &Path,
) -> Result<Client, ClientError> {
    connect_local(places, name, daemon, false, user_unit(daemon).as_ref()).await
}

/// Connects the local desktop client `name` at `places`, launching `daemon`
/// when needed, and opts in to the one-time legacy cutover offer.
/// Read the offer with [`Client::take_cutover_review_pending`].
///
/// # Errors
///
/// The same connection and launch errors as [`connect_or_start`].
pub async fn connect_or_start_for_desktop(
    places: &Places,
    name: &str,
    daemon: &Path,
) -> Result<Client, ClientError> {
    connect_local(places, name, daemon, true, user_unit(daemon).as_ref()).await
}

/// Connects client `name` at `places`, starting `daemon`, or the systemd user
/// `unit` that runs it, as needed and retaining its cutover opt-in. Returns
/// the client or the launch or dial failure.
async fn connect_local(
    places: &Places,
    name: &str,
    daemon: &Path,
    offer_cutover_review: bool,
    unit: Option<&Unit>,
) -> Result<Client, ClientError> {
    let connect =
        || Client::connect_local(places.socket.clone(), name.to_owned(), offer_cutover_review);
    if !Product::built().is_release_build() {
        local_places::check(
            places,
            &local_places::scratch(),
            &[&places.log_file(), &places.refusal_file()],
        )?;
    }
    match connect().await {
        Err(ClientError::Unreachable { source, .. }) if is_absent(&source) => {}
        connected => return connected,
    }
    tracing::debug!(program = %daemon.display(), "starting the daemon");
    let asked = SystemTime::now();
    let mut started = start(places, daemon, unit).await?;
    let deadline = Instant::now() + START_PATIENCE;
    let refused = |status: Option<i32>| {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        stopped(status, places, home.as_deref())
    };
    loop {
        sleep(START_RETRY).await;
        match connect().await {
            Err(ClientError::Unreachable { source, .. }) if is_absent(&source) => {}
            connected => return connected,
        }
        if let Some(status) = started.failed() {
            return Err(refused(status.0));
        }
        if let Some(refusal) = read_refusal(&places.refusal_file(), Some(asked)) {
            return Err(refused(Some(refusal.code().into())));
        }
        if Instant::now() >= deadline {
            if let Some(refusal) = read_refusal(&places.refusal_file(), None) {
                return Err(refused(Some(refusal.code().into())));
            }
            if let Started::Unit(unit) = started {
                return Err(unit.failed(&format!(
                    "nothing answered at {} after it was started",
                    places.socket.display()
                )));
            }
            return Err(ClientError::NotReady {
                socket: places.socket.clone(),
                log: places.log_file(),
            });
        }
    }
}

/// What a daemon that stopped with `status` as it started says: its
/// refusal, with the place it is about, when its status names one.
fn stopped(status: Option<i32>, places: &Places, home: Option<&Path>) -> ClientError {
    let log = places.log_file();
    let Some(refusal) = status.and_then(StartRefusal::from_code) else {
        return ClientError::DaemonFailed { status, log };
    };
    let place = match refusal {
        StartRefusal::ForbiddenPlace => home.and_then(|home| forbidden_place(places, home)),
        StartRefusal::SocketOccupied | StartRefusal::Listen => Some(places.socket.clone()),
        StartRefusal::Store => Some(places.database()),
        _ => None,
    };
    ClientError::DaemonRefused {
        refusal,
        place,
        log,
    }
}

/// The place under `places` that a daemon refused to start on: one Concierge
/// owns, or one the installed app owns in a scratch run. The refusal
/// carries no [`Isolation`], so both are tried, the weaker first.
fn forbidden_place(places: &Places, home: &Path) -> Option<PathBuf> {
    forbidden(places, home, &Isolation::Installed)
        .or_else(|| forbidden(places, home, &local_places::scratch()))
}

/// A systemd user unit that runs the daemon.
struct Unit {
    /// The `systemctl` that reaches the user's service manager.
    systemctl: PathBuf,
    /// The unit's name.
    name: String,
}

impl Unit {
    /// Starts the unit, and answers `false` when there is none to start: no
    /// `systemctl`, or no such unit installed.
    ///
    /// # Errors
    ///
    /// [`ClientError::Service`] with what `systemctl` said when the unit is
    /// installed and doesn't start, and with the last refusal its daemon left
    /// in `refusals`, which may be older than what holds the unit back now.
    async fn start(&self, refusals: &Path) -> Result<bool, ClientError> {
        // shortcut: a user manager `systemctl` can't reach counts as no unit; look in the unit folders if a machine ever has one and no bus.
        if !self
            .run("cat")
            .await
            .is_ok_and(|asked| asked.status.success())
        {
            return Ok(false);
        }
        let asked = self
            .run("start")
            .await
            .map_err(|error| self.failed(&error.to_string()))?;
        if asked.status.success() {
            return Ok(true);
        }
        let said = String::from_utf8_lossy(&asked.stderr);
        let said = match said.trim() {
            "" => "systemctl start failed",
            said => said,
        };
        Err(match read_refusal(refusals, None) {
            Some(refusal) => self.failed(&format!(
                "{said} (its daemon last refused to start: {refusal:?})"
            )),
            None => self.failed(said),
        })
    }

    /// Runs `systemctl --user` with `verb` on the unit, and answers what it
    /// printed and how it ended.
    ///
    /// # Errors
    ///
    /// When `systemctl` doesn't run.
    async fn run(&self, verb: &str) -> io::Result<Output> {
        let mut command = Command::new(&self.systemctl);
        let inherited_appimage =
            std::env::var_os("APPIMAGE").is_some() || std::env::var_os("APPDIR").is_some();
        ensemblr_core::appimage::scrub_launch(command.as_std_mut(), inherited_appimage);
        command
            .args(["--user", verb, &self.name])
            .stdin(Stdio::null())
            .output()
            .await
    }

    /// The failure that names the unit, `reason` and where its daemon logs.
    fn failed(&self, reason: &str) -> ClientError {
        let name = &self.name;
        ClientError::Service {
            reason: format!("{name}: {reason}; its log is `journalctl --user --unit {name}`"),
        }
    }
}

/// The systemd user unit that stands for a request to start `daemon`: on
/// Linux, the channel's own, for the installed build's daemon when no variable
/// moved the places.
fn user_unit(daemon: &Path) -> Option<Unit> {
    let product = Product::built();
    (cfg!(target_os = "linux")
        && is_installed_daemon(
            daemon,
            &daemon_program(),
            product,
            local_places::overridden(),
        ))
    .then(|| Unit {
        systemctl: PathBuf::from("systemctl"),
        name: format!("{}-daemon.service", product.channel.spec().service_name),
    })
}

/// Whether a request for `daemon` is one a service manager's job can serve: a
/// release `product` asking for its `bundled` daemon with nothing
/// `overridden`.
fn is_installed_daemon(daemon: &Path, bundled: &Path, product: Product, overridden: bool) -> bool {
    product.is_release_build() && !overridden && daemon == bundled
}

/// How this client asked the daemon to start.
enum Started<'a> {
    /// A daemon process of this client's own, which it can observe until it
    /// answers.
    Child(Child),
    /// An installed systemd user unit; systemd owns and observes it.
    Unit(&'a Unit),
    /// The app bundle's launchd agent; launchd owns and observes it.
    #[cfg(target_os = "macos")]
    Launchd,
}

/// A child exited unsuccessfully, with a code when the OS supplied one.
struct Failed(Option<i32>);

impl Started<'_> {
    /// A child that stopped unsuccessfully before its socket answered.
    fn failed(&mut self) -> Option<Failed> {
        match self {
            Self::Child(child) => child
                .try_wait()
                .ok()
                .flatten()
                .filter(|status| !status.success())
                .map(|status| Failed(status.code())),
            Self::Unit(_) => None,
            #[cfg(target_os = "macos")]
            Self::Launchd => None,
        }
    }
}

/// Asks for the daemon at `places`: the app bundle's launchd agent on macOS,
/// else the systemd user `unit` when it is installed, else a process of
/// `daemon` of this client's own.
///
/// # Errors
///
/// [`ClientError::Service`] or the errors of
/// spawning the daemon.
async fn start<'a>(
    places: &Places,
    daemon: &Path,
    unit: Option<&'a Unit>,
) -> Result<Started<'a>, ClientError> {
    #[cfg(target_os = "macos")]
    if launchd_compatible(places, daemon) {
        let app_id = Product::built().channel.spec().app_id;
        let daemon = daemon.to_owned();
        let started = tokio::task::spawn_blocking(move || {
            let agent = ensemblr_desktop::launchd::Agent::for_main_bundle(app_id, &daemon)
                .ok_or_else(|| {
                    "the process left its app bundle before launchd started".to_owned()
                })?;
            agent.start().map_err(|error| error.to_string())
        })
        .await
        .map_err(|error| ClientError::Service {
            reason: format!("the launchd request task failed: {error}"),
        })?;
        started.map_err(|reason| ClientError::Service { reason })?;
        return Ok(Started::Launchd);
    }
    if let Some(unit) = unit
        && unit.start(&places.refusal_file()).await?
    {
        return Ok(Started::Unit(unit));
    }
    spawn(places, daemon).map(Started::Child)
}

/// Whether launchd can reproduce exactly this request. A custom daemon,
/// any channel-owned runtime override, or non-default Places must keep the
/// direct-spawn path, whose environment carries those values.
#[cfg(target_os = "macos")]
fn launchd_compatible(places: &Places, daemon: &Path) -> bool {
    let product = Product::built();
    let overridden = product
        .channel
        .spec()
        .environment
        .variables()
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()));
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let login_home = PathBuf::from(objc2_foundation::NSHomeDirectory().to_string());
    matches_launchd_defaults(
        places,
        daemon,
        &daemon_program(),
        home.as_deref(),
        Some(&login_home),
        product,
        overridden,
    ) && ensemblr_desktop::login::main_app::from_bundle(product.channel.spec().app_id)
}

/// Checks whether `places` and `daemon` match the installed bundle's
/// defaults, using the process and login homes and the build's `product`.
/// Runtime overrides require direct spawning.
#[cfg(any(target_os = "macos", test))]
fn matches_launchd_defaults(
    places: &Places,
    daemon: &Path,
    bundled_daemon: &Path,
    process_home: Option<&Path>,
    login_home: Option<&Path>,
    product: Product,
    overridden: bool,
) -> bool {
    if !is_installed_daemon(daemon, bundled_daemon, product, overridden)
        || process_home != login_home
    {
        return false;
    }
    let Some(home) = process_home else {
        return false;
    };
    let env = ensemblr_core::paths::Env {
        home: Some(home.as_os_str().to_owned()),
        ..ensemblr_core::paths::Env::default()
    };
    ensemblr_core::paths::resolve(&env, ensemblr_core::paths::Platform::Macos, product.channel)
        .is_ok_and(|defaults| defaults == *places)
}

/// Whether a failed connect means no daemon is there: no socket, or a
/// socket nobody listens on.
fn is_absent(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::NotFound | ErrorKind::ConnectionRefused
    )
}

/// Where an unpacked AppImage's daemon is unpacked: a folder of the daemon's
/// own, per user (the data directory is) and per version, so no app or CLI
/// exit can delete the daemon's files and a new version never runs from an
/// old copy.
fn extract_base(places: &Places) -> PathBuf {
    places
        .app_cache_dir()
        .join("appimage")
        .join(env!("CARGO_PKG_VERSION"))
}

/// Creates a fresh private extraction directory in `base` for one daemon
/// runtime. A client can die while its runtime is still extracting, so
/// concurrent runtimes must always write to separate directories.
fn new_unpack_dir(base: &Path) -> io::Result<tempfile::TempDir> {
    use std::os::unix::fs::DirBuilderExt;
    let root = base.parent().ok_or(ErrorKind::InvalidInput)?;
    let cache = root.parent().ok_or(ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(cache)?;
    let _cache = ensemblr_core::appimage::secure_cache(cache)?;
    create_unpack_dir(root)?;
    check_unpack_dir(root)?;
    create_unpack_dir(base)?;
    check_unpack_dir(base)?;
    tempfile::Builder::new().prefix("daemon-").tempdir_in(base)
}

/// Creates `path` with private permissions if it does not already exist.
fn create_unpack_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

/// Refuses an extraction ancestor at `path` unless it is a real directory
/// owned and writable only by this user.
fn check_unpack_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt as _;
    let metadata = path.symlink_metadata()?;
    if !metadata.is_dir()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o022 != 0
    {
        return Err(io::Error::other("unsafe AppImage cache root"));
    }
    Ok(())
}

/// Starts `daemon`, detached from this process's standard streams. The
/// child isn't waited for; tokio reaps it if it exits first. Its standard
/// error isn't the journal, whatever this process's is, so `JOURNAL_STREAM`
/// is removed.
///
/// For an image running unpacked, the
/// runtime uses an image's checksum to name its extraction. Each start
/// gets its own parent directory so the app, CLI and other daemon starts
/// cannot touch its files. The runtime deletes the extraction when the
/// daemon exits, and `AppRun` restores the caller's `TMPDIR` before exec.
fn spawn(places: &Places, daemon: &Path) -> Result<Child, ClientError> {
    let product = Product::built();
    let variables = product.channel.spec().environment;
    let appimage = std::env::var_os("APPIMAGE");
    let appdir = std::env::var_os("APPDIR");
    let inherited_appimage = appimage.is_some() || appdir.is_some();
    let executable = std::env::current_exe().ok();
    let image = ensemblr_core::appimage::verified_launcher(
        executable.as_deref(),
        appimage,
        appdir.as_deref(),
    );
    let mut command = daemon_command(daemon, image.as_deref(), inherited_appimage);
    for (name, _) in std::env::vars_os() {
        if is_inherited_ensemblr(&name) && !is_ours(&name, product.channel) {
            command.env_remove(name);
        }
    }
    if !product.is_release_build() {
        command.env(variables.keyring_service, keyring_service(product)?);
    }
    command
        .env_remove("JOURNAL_STREAM")
        .env(variables.root, &places.root)
        .env(variables.config_dir, &places.config_dir)
        .env(variables.data_dir, &places.data_dir)
        .env(variables.socket, &places.socket)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let unpack_dir = (image.is_some() && ensemblr_core::appimage::is_extracted(appdir.as_deref()))
        .then(|| extract_base(places))
        .map(|base| {
            new_unpack_dir(&base)
                .map_err(|source| ClientError::AppImageCache { path: base, source })
        })
        .transpose()?;
    if let Some(dir) = &unpack_dir {
        command.envs(ensemblr_core::appimage::private_extract_env(
            dir.path(),
            std::env::var_os("TMPDIR"),
        ));
    }
    let child = command.spawn().map_err(|source| ClientError::Spawn {
        program: daemon.to_owned(),
        source,
    })?;
    if let Some(dir) = unpack_dir {
        let _ = dir.keep();
    }
    Ok(child)
}

/// Prepares a child command for `daemon` or the verified `image`. Uses
/// `inherited_appimage` to decide whether to discard the library search path.
fn daemon_command(daemon: &Path, image: Option<&Path>, inherited_appimage: bool) -> Command {
    let mut command = Command::new(image.unwrap_or(daemon));
    ensemblr_core::appimage::scrub_launch(command.as_std_mut(), inherited_appimage);
    if image.is_some() {
        command.arg("daemon");
    }
    command
}

#[cfg(test)]
mod tests;
