//! Starting the daemon when no socket answers (phase 4 plan §4.3).
//!
//! A client in the macOS app bundle starts its channel's launchd agent, so
//! the daemon belongs to the system and survives the app or CLI. An
//! unbundled developer build, and every other platform, spawns the daemon
//! with its standard streams on `/dev/null`, and with this process's
//! environment minus every `ENSEMBLR_*` variable but Ensemblr Next's own
//! (ADR 0106): Ensemblr 0.2 sets them in every terminal, its control token
//! among them. A daemon program outside an AppImage's mount takes no
//! arguments. Inside one it starts through the AppImage file with the
//! `daemon` argument, so it mounts or unpacks a copy of its own, and an
//! image running unpacked (the variable, or the runtime's flag, which shows
//! only in `APPDIR`'s folder name) unpacks it into a private folder of its
//! own with `NO_CLEANUP`, away from the folder the app's and the CLI's exits
//! delete. The daemon calls `setsid` itself, so it outlives the client. Two clients racing
//! start two daemons; the one that loses the socket exits 0, and both
//! clients connect to the winner.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use ensemblr_core::env::{is_inherited_ensemblr, is_ours};
use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, Product};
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
/// executable, else `ensemblr-daemon` on `PATH`.
#[must_use]
pub fn daemon_program() -> PathBuf {
    std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(DAEMON))
        .filter(|program| program.is_file())
        .unwrap_or_else(|| PathBuf::from(DAEMON))
}

/// Connects to the daemon at `places.socket`, starting `daemon` first when
/// nothing is there to answer. The daemon is told `places` through its
/// `ENSEMBLR_NEXT_*` variables, so it listens where this client looks.
///
/// # Errors
///
/// The errors of [`Client::connect`], and [`ClientError::Spawn`],
/// [`ClientError::DaemonFailed`] or [`ClientError::NotReady`] when the
/// daemon couldn't be started.
pub async fn connect_or_start(
    places: &Places,
    name: &str,
    daemon: &Path,
) -> Result<Client, ClientError> {
    match Client::connect(&places.socket, name).await {
        Err(ClientError::Unreachable { source, .. }) if is_absent(&source) => {}
        connected => return connected,
    }
    let unpack_into = unpacking_base(places, daemon);
    let _one_start_at_a_time = match &unpack_into {
        Some(base) => {
            let held = lock_unpack_folder(base.clone()).await?;
            match Client::connect(&places.socket, name).await {
                Err(ClientError::Unreachable { source, .. }) if is_absent(&source) => {}
                connected => return connected,
            }
            Some(held)
        }
        None => None,
    };
    tracing::debug!(program = %daemon.display(), "starting the daemon");
    let asked = SystemTime::now();
    let mut started = start(places, daemon, unpack_into.as_deref()).await?;
    let deadline = Instant::now() + START_PATIENCE;
    let refused = |status: Option<i32>| {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        stopped(status, places, home.as_deref(), Product::built().channel)
    };
    loop {
        sleep(START_RETRY).await;
        match Client::connect(&places.socket, name).await {
            Err(ClientError::Unreachable { source, .. }) if is_absent(&source) => {}
            connected => return connected,
        }
        // Exiting 0 is losing the race to another daemon, which will
        // answer; anything else is a daemon that can't run.
        if let Some(status) = started.failed() {
            return Err(refused(status.0));
        }
        // A daemon launchd started can't hand its status here; it leaves
        // its refusal in a file, written since this start was asked for.
        if let Some(refusal) = read_refusal(&places.refusal_file(), Some(asked)) {
            return Err(refused(Some(refusal.code().into())));
        }
        if Instant::now() >= deadline {
            // launchd may hold back a daemon that keeps refusing, so the
            // last refusal still says more than a timeout does.
            if let Some(refusal) = read_refusal(&places.refusal_file(), None) {
                return Err(refused(Some(refusal.code().into())));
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
fn stopped(
    status: Option<i32>,
    places: &Places,
    home: Option<&Path>,
    channel: Channel,
) -> ClientError {
    let log = places.log_file();
    let Some(refusal) = status.and_then(StartRefusal::from_code) else {
        return ClientError::DaemonFailed { status, log };
    };
    let place = match refusal {
        StartRefusal::ForbiddenPlace => {
            home.and_then(|home| ensemblr_core::paths::forbidden(places, home, channel))
        }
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

/// How this client asked the daemon to start.
enum Started {
    /// A development or non-macOS daemon process, which this client can
    /// observe until it answers.
    Child(Child),
    /// The app bundle's launchd agent; launchd owns and observes it.
    #[cfg(target_os = "macos")]
    Launchd,
}

/// A child exited unsuccessfully, with a code when the OS supplied one.
struct Failed(Option<i32>);

impl Started {
    /// A child that stopped unsuccessfully before its socket answered.
    fn failed(&mut self) -> Option<Failed> {
        match self {
            Self::Child(child) => child
                .try_wait()
                .ok()
                .flatten()
                .filter(|status| !status.success())
                .map(|status| Failed(status.code())),
            #[cfg(target_os = "macos")]
            Self::Launchd => None,
        }
    }
}

/// Starts this product's packaged launchd agent on macOS. A binary outside
/// the bundle keeps the development direct-spawn path.
#[cfg(target_os = "macos")]
async fn start(
    places: &Places,
    daemon: &Path,
    unpack_into: Option<&Path>,
) -> Result<Started, ClientError> {
    if launchd_compatible(places, daemon) {
        let app_id = Product::built().channel.spec().app_id;
        let daemon = daemon.to_owned();
        let started = tokio::task::spawn_blocking(move || {
            let agent = ensemblr_desktop::launchd::Agent::for_main_bundle(app_id, &daemon)
                .ok_or_else(|| {
                    "the process left its app bundle before launchd started".to_owned()
                })?;
            agent.start()
        })
        .await
        .map_err(|error| ClientError::Launchd {
            reason: format!("the launchd request task failed: {error}"),
        })?;
        started.map_err(|reason| ClientError::Launchd { reason })?;
        return Ok(Started::Launchd);
    }
    spawn(places, daemon, unpack_into).map(Started::Child)
}

/// Starts a detached child on platforms without launchd.
#[cfg(not(target_os = "macos"))]
fn start(
    places: &Places,
    daemon: &Path,
    unpack_into: Option<&Path>,
) -> std::future::Ready<Result<Started, ClientError>> {
    std::future::ready(spawn(places, daemon, unpack_into).map(Started::Child))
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

/// Pure half of [`launchd_compatible`], also exercised on Linux.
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
    if overridden || daemon != bundled_daemon || process_home != login_home {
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

/// The private folder `daemon` unpacks into, when it is in an AppImage
/// running unpacked (`APPIMAGE_EXTRACT_AND_RUN`, or the runtime's
/// `--appimage-extract-and-run`, which sets no variable and shows only in
/// `APPDIR`'s folder name), else `None`.
fn unpacking_base(places: &Places, daemon: &Path) -> Option<PathBuf> {
    ensemblr_core::appimage::launcher(
        daemon,
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
    )?;
    ensemblr_core::appimage::is_extracted(
        std::env::var_os(ensemblr_core::appimage::EXTRACT_AND_RUN).as_deref(),
        std::env::var_os("APPDIR").as_deref(),
    )
    .then(|| extract_base(places))
}

/// Creates `base` for the user alone, with its parents.
fn create_private(base: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(base)
}

/// Creates `base` and takes the exclusive lock on the file in it, waiting
/// for another client that holds it. The runtime has no lock of its own and
/// unpacks every run into the same folder over what is there, so two daemons
/// starting at once would write over each other's files. The lock lasts as
/// long as the returned file does, and the kernel drops it if its holder
/// dies. A client that waited connects to the daemon the first one started
/// before it starts another.
///
/// # Errors
///
/// [`ClientError::Spawn`] when the folder or the lock file can't be made or
/// locked.
async fn lock_unpack_folder(base: PathBuf) -> Result<std::fs::File, ClientError> {
    let failed = |program: PathBuf| move |source: io::Error| ClientError::Spawn { program, source };
    let in_base = base.clone();
    tokio::task::spawn_blocking(move || {
        create_private(&in_base)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(in_base.join(".start.lock"))?;
        file.lock()?;
        Ok(file)
    })
    .await
    .map_err(|error| io::Error::other(error.to_string()))
    .and_then(|locked| locked)
    .map_err(failed(base))
}

/// The command that starts `daemon`. Inside an AppImage's mount the daemon
/// would lose its files when the app or a one-shot `cli` exits and the image
/// unmounts, so it starts through the AppImage file (`daemon` argument),
/// which mounts or unpacks a copy of its own. [`spawn`] adds what an
/// unpacked image needs.
fn daemon_command(daemon: &Path) -> Command {
    let appimage = ensemblr_core::appimage::launcher(
        daemon,
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
    );
    let Some(appimage) = appimage else {
        return Command::new(daemon);
    };
    let mut command = Command::new(appimage);
    command.arg("daemon");
    command
}

/// Starts `daemon`, detached from this process's standard streams. The
/// child isn't waited for; tokio reaps it if it exits first. Its standard
/// error isn't the journal, whatever this process's is, so `JOURNAL_STREAM`
/// is removed.
///
/// With `unpack_into`, the private folder of an image running unpacked
/// ([`unpacking_base`]), the daemon unpacks there and keeps its copy: the
/// runtime unpacks every run of one image into the same folder and deletes
/// it when that run exits, so otherwise the app's or the CLI's exit would
/// delete the daemon's files. AppRun restores the caller's `TMPDIR` before
/// it runs the daemon. The variables are set after the inherited ones are
/// removed, so no inherited `ENSEMBLR_*` can undo them.
fn spawn(places: &Places, daemon: &Path, unpack_into: Option<&Path>) -> Result<Child, ClientError> {
    let product = Product::built();
    let variables = product.channel.spec().environment;
    let mut command = daemon_command(daemon);
    for (name, _) in std::env::vars_os() {
        if is_inherited_ensemblr(&name) && !is_ours(&name, product.channel) {
            command.env_remove(name);
        }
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
    if let Some(base) = unpack_into {
        command.envs(ensemblr_core::appimage::daemon_extract_env(
            base,
            std::env::var_os("TMPDIR"),
        ));
    }
    command.spawn().map_err(|source| ClientError::Spawn {
        program: daemon.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::paths::{Env, Platform, resolve};
    use ensemblr_core::product::{Channel, Product, UpdatePolicy};

    use ensemblr_protocol::start::StartRefusal;

    use super::{extract_base, lock_unpack_folder, matches_launchd_defaults, stopped};
    use crate::ClientError;

    #[test]
    fn a_daemon_refused_for_another_channels_folder_names_that_folder() {
        let home = Path::new("/Users/tester");
        let places = ensemblr_core::paths::Places::under(&home.join("qa/ensemblr"));
        let error = stopped(
            Some(StartRefusal::ForbiddenPlace.code().into()),
            &places,
            Some(&home.join("qa")),
            Channel::Dev,
        );
        let ClientError::DaemonRefused {
            refusal,
            place,
            log,
        } = error
        else {
            panic!("{error:?}");
        };
        assert_eq!(refusal, StartRefusal::ForbiddenPlace);
        assert!(place.is_some_and(|place| place.starts_with(home.join("qa/ensemblr"))));
        assert_eq!(log, places.log_file());
    }

    #[test]
    fn a_daemon_that_stopped_with_an_unknown_status_only_points_at_its_log() {
        let places = ensemblr_core::paths::Places::under(Path::new("/tmp/isolated"));
        for status in [Some(1), None] {
            let error = stopped(status, &places, Some(Path::new("/tmp")), Channel::Dev);
            assert!(
                matches!(&error, ClientError::DaemonFailed { status: got, .. } if *got == status),
                "{error:?}"
            );
        }
        let occupied = stopped(
            Some(StartRefusal::SocketOccupied.code().into()),
            &places,
            None,
            Channel::Dev,
        );
        assert!(
            matches!(&occupied, ClientError::DaemonRefused { place: Some(socket), .. } if *socket == places.socket),
            "{occupied:?}"
        );
    }

    #[test]
    fn an_unpacked_daemon_gets_a_folder_per_user_and_version_in_the_app_cache() {
        let places = ensemblr_core::paths::Places::under(Path::new("/tmp/isolated"));
        let base = extract_base(&places);
        assert!(base.starts_with(places.app_cache_dir()));
        assert!(base.ends_with(env!("CARGO_PKG_VERSION")));
    }

    #[tokio::test]
    async fn a_second_start_waits_for_the_first_to_let_go_of_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("appimage/0.0.0");
        let first = lock_unpack_folder(base.clone()).await.unwrap();
        let other = std::fs::File::open(base.join(".start.lock")).unwrap();
        assert!(matches!(
            other.try_lock(),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        drop(first);
        assert!(other.try_lock().is_ok());
    }

    #[test]
    fn launchd_is_only_for_the_bundled_daemon_at_channel_defaults() {
        let home = Path::new("/Users/tester");
        let bundled = Path::new("/Applications/Ensemblr.app/Contents/MacOS/ensemblr-daemon");
        for channel in [Channel::Release, Channel::Dev] {
            let product = Product {
                channel,
                update_policy: UpdatePolicy::Developer,
            };
            let defaults = resolve(
                &Env {
                    home: Some(home.as_os_str().to_owned()),
                    ..Env::default()
                },
                Platform::Macos,
                channel,
            )
            .unwrap();

            assert!(matches_launchd_defaults(
                &defaults,
                bundled,
                bundled,
                Some(home),
                Some(home),
                product,
                false,
            ));
            assert!(!matches_launchd_defaults(
                &ensemblr_core::paths::Places::under(Path::new("/tmp/isolated")),
                bundled,
                bundled,
                Some(home),
                Some(home),
                product,
                false,
            ));
            assert!(!matches_launchd_defaults(
                &defaults,
                Path::new("/tmp/custom-daemon"),
                bundled,
                Some(home),
                Some(home),
                product,
                false,
            ));
            assert!(!matches_launchd_defaults(
                &defaults,
                bundled,
                bundled,
                Some(home),
                Some(home),
                product,
                true,
            ));
            assert!(!matches_launchd_defaults(
                &defaults,
                bundled,
                bundled,
                Some(Path::new("/tmp/custom-home")),
                Some(home),
                product,
                false,
            ));
        }
    }
}
