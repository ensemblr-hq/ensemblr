//! `ensemblr-daemon`: `--version`, or the daemon. It detaches into its own
//! session, logs to `places.log_file()` (or journald under systemd),
//! refuses Concierge's places (and in developer builds, the installed
//! app's too), registers its signals
//! before it listens, and shuts down on SIGTERM, SIGINT or a client's
//! `Stop`.
//!
//! A client starts it when it finds no socket (`ensemblr-client`'s
//! `connect_or_start`), with no arguments and its standard streams on
//! `/dev/null`; `just ensemblr-daemon-start` runs it as a systemd user unit
//! instead. A second daemon that loses the race for the socket exits 0.
//!
//! It logs to the file `ENSEMBLR_LOG_FILE` names, an absolute path or
//! one under `~/`. Without one it logs to the journal when systemd started
//! it, and to `daemon.log` in its data directory otherwise.
//! `ENSEMBLR_LOG` picks what gets logged, in `tracing`'s target
//! syntax: `info` (the default), `debug`, or `info,ensemblr_daemon=debug`.
//!
//! It offers the fake Harness only under `ENSEMBLR_FAKE_HARNESS=1`
//! (`fake_from_env`), and refuses to start when the fake's other variables
//! don't read. `ENSEMBLR_HARNESSES=0` keeps it from looking for
//! Claude Code, Codex and Pi, for the tests that start this binary. Under
//! either test switch it keeps secrets in memory. The fake Harness reaches
//! only the Linear endpoint in `ENSEMBLR_FAKE_LINEAR`, when set (phase 14).
//!
//! `ENSEMBLR_PORT_RANGE`, such as `50000-50999`, moves the ports new Workspaces get from 41000-41999; it
//! refuses to start when the value doesn't read (ADR 0196).

use std::env;
use std::ffi::OsStr;
use std::fs::{DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use ensemblr_core::paths::{Isolation, Places, PlacesError};
use ensemblr_core::port::{self, InvalidRange};
use ensemblr_core::product::{Product, keyring_service};
use ensemblr_daemon::{
    Config, Daemon, FakeEnvError, IntegrationsConfig, StartError, StoreChoice, fake_from_env_for,
};
use ensemblr_protocol::places as local_places;
use ensemblr_protocol::start::{StartRefusal, clear_refusal, write_refusal};
use tokio::signal::unix::{SignalKind, signal};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

/// jemalloc, not the system's malloc: glibc's kept growing the daemon's RSS
/// over a long run while its live heap stayed flat (ADR 0118).
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// jemalloc's options, which it reads from this symbol when it starts: one
/// arena for every thread. Its default, an arena per thread for tokio's
/// worker per core, held 4 MB more under load (ADR 0118).
#[expect(
    unsafe_code,
    reason = "jemalloc finds its options under this exported C name"
)]
#[unsafe(export_name = "_rjem_malloc_conf")]
static MALLOC_CONF: &[u8; 10] = b"narenas:1\0";

/// How long work still running once the daemon has shut down may keep it
/// from exiting.
const EXIT_GRACE: Duration = Duration::from_secs(1);

/// Why the daemon couldn't run.
#[derive(Debug, thiserror::Error)]
enum MainError {
    #[error("couldn't start the async runtime")]
    Runtime(#[source] io::Error),
    #[error("couldn't restart the updated application")]
    UpdateRelaunch(#[source] io::Error),
    #[error("couldn't listen for signals")]
    Signals(#[source] io::Error),
    #[error(transparent)]
    Start(#[from] StartError),
    #[error(transparent)]
    Fake(#[from] FakeEnvError),
    #[error(transparent)]
    Keyring(#[from] ensemblr_core::product::InstalledKeyring),
    #[error("{name} doesn't read")]
    PortRange {
        name: &'static str,
        #[source]
        source: InvalidRange,
    },
}

/// Validates the daemon's places and starts it in its own process group
/// so it survives the client's terminal closing, or prints its version.
fn main() -> ExitCode {
    if let Some(status) = ensemblr_update::daemon::self_check_entry(
        env!("CARGO_PKG_VERSION"),
        ensemblr_daemon::STORE_FORMATS,
    ) {
        return status;
    }
    let product = Product::built();
    if env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == "--version")
    {
        return print_version();
    }
    let places = match local_places::resolve() {
        Ok(places) => places,
        Err(error) => return places_failed(&error),
    };
    let config = base_config(places, product);
    let places = &config.places;
    let log = named_log(product);
    let default_log = places.log_file();
    let refusal_file = places.refusal_file();
    if let Err(error) = local_places::check(
        places,
        &config.isolation,
        &[
            log.as_deref().unwrap_or(&default_log),
            &default_log,
            &refusal_file,
            &places.config_file(),
            &places.database(),
        ],
    ) {
        return places_failed(&error);
    }
    let detached = rustix::process::setsid().is_ok();
    init_logging(log.as_deref(), &default_log, product);
    match run(config, detached) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %describe(&error), "the daemon stopped");
            let Some(refusal) = refusal(&error) else {
                return exit_code(&error);
            };
            if refusal != StartRefusal::ForbiddenPlace
                && let Err(error) = write_refusal(&refusal_file, refusal)
            {
                tracing::warn!(%error, file = %refusal_file.display(), "couldn't write why the daemon stopped");
            }
            ExitCode::from(refusal.code())
        }
    }
}

/// Configures `places` for `product` before reading the Harness switches.
fn base_config(places: Places, product: Product) -> Config {
    let base = Config::new(places);
    Config {
        product,
        isolation: if product.is_release_build() {
            Isolation::Installed
        } else {
            base.isolation
        },
        ..base
    }
}

/// The refusal that stopped the daemon, when a client can be told one.
fn refusal(error: &MainError) -> Option<StartRefusal> {
    match error {
        MainError::Runtime(_) | MainError::Signals(_) | MainError::UpdateRelaunch(_) => None,
        MainError::Fake(_) | MainError::Keyring(_) | MainError::PortRange { .. } => {
            Some(StartRefusal::Environment)
        }
        MainError::Start(start) => match start {
            StartError::Forbidden { .. } => Some(StartRefusal::ForbiddenPlace),
            StartError::InUse { .. }
            | StartError::DataInUse { .. }
            | StartError::UpdateRestart(_)
            | StartError::UpdateStartup(_) => None,
            StartError::Occupied { .. } => Some(StartRefusal::SocketOccupied),
            StartError::Listen { .. } => Some(StartRefusal::Listen),
            StartError::Directory { .. } => Some(StartRefusal::Directory),
            StartError::Store { .. } => Some(StartRefusal::Store),
            StartError::Watch(_) => Some(StartRefusal::Watch),
        },
    }
}

/// The exit status of an error that isn't a refusal: losing the race for
/// the socket is fine, anything else a failure.
fn exit_code(error: &MainError) -> ExitCode {
    if matches!(error, MainError::Start(StartError::InUse { .. })) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Runs `config` on a runtime, handling hangups only when `detached`.
fn run(config: Config, detached: bool) -> Result<(), MainError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(MainError::Runtime)?;
    let served = runtime.block_on(serve(config, detached));
    runtime.shutdown_timeout(EXIT_GRACE);
    served
}

/// Starts `base` with the requested Harnesses, then serves until stopped.
/// Registers signals before opening the socket, including SIGHUP when `detached`.
async fn serve(base: Config, detached: bool) -> Result<(), MainError> {
    let mut terminate = signal(SignalKind::terminate()).map_err(MainError::Signals)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(MainError::Signals)?;
    let (shutdown, mut stopping) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
        shutdown.send_replace(true);
    });
    if detached {
        drop(signal(SignalKind::hangup()).map_err(MainError::Signals)?);
    }
    let product = base.product;
    let fake = fake_from_env_for(product.channel, |name| env::var_os(name))?;
    if fake.is_some() {
        tracing::info!("the fake Harness is on");
    }
    let environment = product.channel.spec().environment;
    let harnesses = env::var_os(environment.harnesses).is_none_or(|value| value != "0");
    let integrations = integrations(fake.is_some(), harnesses, product);
    if integrations.secret_store == StoreChoice::Os {
        keyring_service(product)?;
    }
    let ports =
        port::ports_from(env::var_os(environment.port_range).as_deref()).map_err(|source| {
            MainError::PortRange {
                name: environment.port_range,
                source,
            }
        })?;
    if ports != port::PORTS {
        tracing::info!(
            from = ports.start(),
            to = ports.end(),
            "new Workspaces get ports in this range"
        );
    }
    let refusal_file = base.places.refusal_file();
    let config = Config {
        fake,
        harnesses,
        integrations,
        path: ensemblr_harness::with_install_directories(&base.path),
        ports,
        ..base
    };
    let daemon = match Daemon::start_with_shutdown(config, stopping.clone()).await {
        Ok(daemon) => daemon,
        Err(StartError::InUse { socket }) => {
            tracing::info!(socket = %socket.display(), "another daemon is running; leaving it be");
            return Ok(());
        }
        Err(StartError::UpdateRestart(relaunch)) => {
            if *stopping.borrow() {
                return Ok(());
            }
            return ensemblr_daemon::relaunch_update(*relaunch).map_err(MainError::UpdateRelaunch);
        }
        Err(error) => return Err(error.into()),
    };
    if let Err(error) = clear_refusal(&refusal_file) {
        tracing::warn!(%error, file = %refusal_file.display(), "couldn't clear an old refusal");
    }
    let updating = tokio::select! {
        biased;
        _ = stopping.wait_for(|stopped| *stopped) => false,
        () = daemon.stopped() => false,
        () = daemon.update_restart_due() => true,
    };
    let relaunch = daemon.finish_update_on_shutdown().await;
    daemon.shutdown().await;
    if !updating || *stopping.borrow() {
        return Ok(());
    }
    relaunch.map_or(Ok(()), |relaunch| {
        ensemblr_daemon::relaunch_update(relaunch).map_err(MainError::UpdateRelaunch)
    })
}

/// The integrations for `product`, with in-memory secrets under the fake
/// Harness or when real Harness discovery is disabled.
fn integrations(fake: bool, harnesses: bool, product: Product) -> IntegrationsConfig {
    if !fake {
        return if harnesses {
            IntegrationsConfig::production()
        } else {
            IntegrationsConfig {
                secret_store: StoreChoice::Memory,
                ..IntegrationsConfig::production()
            }
        };
    }
    let environment = product.channel.spec().environment;
    let linear = env::var(environment.fake_linear).ok().map(|base| {
        let client = env::var(environment.fake_linear_client).unwrap_or_default();
        ensemblr_linear::Endpoints::local(&base, &client)
    });
    IntegrationsConfig {
        kaneo: ensemblr_kaneo::Endpoints::cloud(),
        linear,
        secret_store: StoreChoice::Memory,
    }
}

/// `ensemblr-daemon --version`, the one argument it takes.
fn print_version() -> ExitCode {
    let product = Product::built();
    let version = env!("CARGO_PKG_VERSION");
    match writeln!(
        io::stdout().lock(),
        "ensemblr-daemon {version} ({:?}, {:?})",
        product.channel,
        product.update_policy
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("couldn't print the version: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Says why the places couldn't be worked out, before there is a log.
fn places_failed(error: &PlacesError) -> ExitCode {
    eprintln!("ensemblr-daemon: couldn't work out where to keep its state: {error}");
    let refusal = if matches!(error, PlacesError::Forbidden { .. }) {
        StartRefusal::ForbiddenPlace
    } else {
        StartRefusal::Places
    };
    ExitCode::from(refusal.code())
}

/// Resolves the optional log-file override for `product` without opening it.
fn named_log(product: Product) -> Option<PathBuf> {
    let environment = product.channel.spec().environment;
    env::var_os(environment.log_file).and_then(|value| {
        let path = log_file_path(&value, env::var_os("HOME").as_deref().map(Path::new));
        if path.is_none() {
            eprintln!(
                "{} isn't an absolute path or one under ~/; ignoring it",
                environment.log_file
            );
        }
        path
    })
}

/// Logs to `named` if set, else journald or `default`, with stderr as a fallback.
fn init_logging(named: Option<&Path>, default: &Path, product: Product) {
    let environment = product.channel.spec().environment;
    let filter = env::var(environment.log)
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    if named.is_none() && env::var_os("JOURNAL_STREAM").is_some() {
        match tracing_journald::layer() {
            Ok(journald) => {
                tracing_subscriber::registry()
                    .with(
                        journald
                            .with_syslog_identifier(if product.is_release_build() {
                                "ensemblr-daemon".to_owned()
                            } else {
                                "ensemblr-local-daemon".to_owned()
                            })
                            .with_filter(filter),
                    )
                    .init();
                return;
            }
            Err(error) => eprintln!("couldn't reach the journal: {error}"),
        }
    }
    let file = named.unwrap_or(default);
    if let Err(error) = append_output_to(file) {
        eprintln!(
            "couldn't open {}, logging to stderr: {error}",
            file.display()
        );
    }
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
        .init();
}

/// The file `ENSEMBLR_LOG_FILE` names: an absolute path, or one that starts with
/// `~/`, under `home`. A bare `~` names no file.
fn log_file_path(value: &OsStr, home: Option<&Path>) -> Option<PathBuf> {
    let path = Path::new(value);
    let Ok(rest) = path.strip_prefix("~") else {
        return path.is_absolute().then(|| path.to_path_buf());
    };
    if rest.as_os_str().is_empty() {
        return None;
    }
    let path = home?.join(rest);
    path.is_absolute().then_some(path)
}

/// Appends standard output and standard error, panics included, to `path`,
/// creating it, and its folder private to the user, when they're missing.
fn append_output_to(path: &Path) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    rustix::stdio::dup2_stdout(&file)?;
    rustix::stdio::dup2_stderr(&file)?;
    Ok(())
}

/// `error` and its sources, one after the other.
fn describe(error: &dyn std::error::Error) -> String {
    std::iter::successors(Some(error), |&error| error.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use ensemblr_core::paths::{Env, Isolation, resolve, resolve_for};
    use ensemblr_core::product::Product;
    use ensemblr_daemon::StoreChoice;
    use ensemblr_protocol::places::platform;

    use super::{base_config, integrations, log_file_path};

    /// Real Harness discovery leaves the developer daemon in scratch places.
    #[test]
    fn a_developer_daemon_uses_scratch_places_with_real_harnesses() {
        let product = Product::development();
        let env = Env {
            home: Some("/home/tester".into()),
            xdg_runtime_dir: Some("/run/user/123".into()),
            ..Env::default()
        };
        let installed = resolve(&env, platform(), product.channel).unwrap();
        let places = resolve_for(&env, platform(), product).unwrap();
        let config = base_config(places, product);
        assert!(config.harnesses);
        assert!(matches!(config.isolation, Isolation::Scratch { .. }));
        assert_ne!(config.places.root, installed.root);
        assert_ne!(config.places.config_dir, installed.config_dir);
        assert_ne!(config.places.data_dir, installed.data_dir);
        assert_ne!(config.places.socket, installed.socket);
    }

    /// Either test switch keeps secrets off the OS keyring.
    #[test]
    fn test_daemons_keep_secrets_in_memory() {
        let developer = Product::development();
        assert_eq!(
            integrations(false, false, developer).secret_store,
            StoreChoice::Memory
        );
        assert_eq!(
            integrations(true, true, developer).secret_store,
            StoreChoice::Memory
        );
        assert_eq!(
            integrations(false, true, developer).secret_store,
            StoreChoice::Os
        );
    }

    /// Accepts absolute paths and expands paths under the home directory.
    #[test]
    fn the_log_file_is_absolute_or_under_the_home_folder() {
        let home = Some(Path::new("/home/me"));
        let path = |value: &str| log_file_path(value.as_ref(), home);

        assert_eq!(
            path("~/logs/daemon.log"),
            Some(PathBuf::from("/home/me/logs/daemon.log"))
        );
        assert_eq!(
            path("/var/log/ensemblr.log"),
            Some(PathBuf::from("/var/log/ensemblr.log"))
        );
        for refused in ["", "~", "~/", "daemon.log", "~other/daemon.log"] {
            assert_eq!(path(refused), None, "{refused:?}");
        }
        assert_eq!(log_file_path("~/daemon.log".as_ref(), None), None);
    }
}
