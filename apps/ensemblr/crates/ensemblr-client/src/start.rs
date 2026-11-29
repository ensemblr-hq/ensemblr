//! Starting the daemon when no socket answers (phase 4 plan §4.3).
//!
//! A client in the macOS app bundle starts its channel's launchd agent, so
//! the daemon belongs to the system and survives the app or CLI. An
//! unbundled developer build, and every other platform, spawns the daemon
//! with no arguments and its standard streams on `/dev/null`, and with this
//! process's environment minus every
//! `ENSEMBLR_*` variable but the overrides `ProductEnvironment` names (ADR 0106,
//! ADR 0218): Ensemblr 0.2
//! sets them in every terminal, its control token among them. The daemon
//! calls `setsid` itself, so it outlives the client. Two clients racing
//! start two daemons; the one that loses the socket exits 0, and both
//! clients connect to the winner.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Stdio;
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
/// A daemon that exits successfully lost the socket race. A launchd
/// daemon reports a refusal through its refusal file. If launchd holds
/// back a repeatedly failing daemon, its last refusal explains the timeout.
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
    connect_local(places, name, daemon, false).await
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
    connect_local(places, name, daemon, true).await
}

/// Connects client `name` at `places`, starting `daemon` as needed and
/// retaining its cutover opt-in. Returns the client or the launch or dial failure.
async fn connect_local(
    places: &Places,
    name: &str,
    daemon: &Path,
    offer_cutover_review: bool,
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
    let mut started = start(places, daemon).await?;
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
async fn start(places: &Places, daemon: &Path) -> Result<Started, ClientError> {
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
    spawn(places, daemon).map(Started::Child)
}

/// Starts a detached child on platforms without launchd.
#[cfg(not(target_os = "macos"))]
fn start(places: &Places, daemon: &Path) -> std::future::Ready<Result<Started, ClientError>> {
    std::future::ready(spawn(places, daemon).map(Started::Child))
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
    if !product.is_release_build()
        || overridden
        || daemon != bundled_daemon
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

/// Starts `daemon` with `places` and detached standard streams. It cannot
/// inherit the parent's journald stream or use its installed keyring service
/// in a developer build. Tokio reaps the child if it exits first.
fn spawn(places: &Places, daemon: &Path) -> Result<Child, ClientError> {
    let product = Product::built();
    let variables = product.channel.spec().environment;
    let mut command = Command::new(daemon);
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

    use super::{matches_launchd_defaults, stopped};
    use crate::ClientError;

    #[test]
    fn a_daemon_refused_for_a_forbidden_folder_names_that_folder() {
        let home = Path::new("/Users/tester");
        for forbidden_dir in [".config/concierge", "Ensemblr"] {
            let places = ensemblr_core::paths::Places::under(&home.join(forbidden_dir));
            let error = stopped(
                Some(StartRefusal::ForbiddenPlace.code().into()),
                &places,
                Some(home),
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
            assert!(
                place.is_some_and(|place| place.starts_with(home.join(forbidden_dir))),
                "{forbidden_dir}"
            );
            assert_eq!(log, places.log_file());
        }
    }

    #[test]
    fn a_daemon_that_stopped_with_an_unknown_status_only_points_at_its_log() {
        let places = ensemblr_core::paths::Places::under(Path::new("/tmp/isolated"));
        for status in [Some(1), None] {
            let error = stopped(status, &places, Some(Path::new("/tmp")));
            assert!(
                matches!(&error, ClientError::DaemonFailed { status: got, .. } if *got == status),
                "{error:?}"
            );
        }
        let occupied = stopped(
            Some(StartRefusal::SocketOccupied.code().into()),
            &places,
            None,
        );
        assert!(
            matches!(&occupied, ClientError::DaemonRefused { place: Some(socket), .. } if *socket == places.socket),
            "{occupied:?}"
        );
    }

    /// Installed defaults may use launchd only for the bundled daemon.
    #[test]
    fn launchd_is_only_for_the_bundled_daemon_at_channel_defaults() {
        let home = Path::new("/Users/tester");
        let bundled = Path::new("/Applications/Ensemblr.app/Contents/MacOS/ensemblr-daemon");
        {
            let channel = Channel::Release;
            let product = Product {
                channel,
                update_policy: UpdatePolicy::SelfUpdating,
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
