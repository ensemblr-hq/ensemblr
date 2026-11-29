//! `ensemblr-daemon`: `--version`, or the daemon. It detaches into its own
//! session, logs to `places.log_file()` (or journald under systemd),
//! refuses Concierge's places (and, when it runs the fake Harness or looks
//! for no Harness, the installed app's too), registers its signals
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
//! the fake it keeps secrets in memory and reaches no Linear but the one
//! `ENSEMBLR_FAKE_LINEAR` names, the bench's fake (phase 14).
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
use ensemblr_core::product::Product;
use ensemblr_daemon::{
    Config, Daemon, FakeEnvError, IntegrationsConfig, StartError, StoreChoice, fake_from_env_for,
};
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
    #[error("couldn't listen for signals")]
    Signals(#[source] io::Error),
    #[error(transparent)]
    Start(#[from] StartError),
    #[error(transparent)]
    Fake(#[from] FakeEnvError),
    #[error("{name} doesn't read")]
    PortRange {
        name: &'static str,
        #[source]
        source: InvalidRange,
    },
}

fn main() -> ExitCode {
    let product = Product::built();
    if env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == "--version")
    {
        return print_version();
    }
    // A client that starts the daemon leaves it in the client's process
    // group; a session of its own keeps it running when the client's
    // terminal goes. Under systemd, or in a shell's foreground, it leads a
    // process group already and this fails, which is fine.
    let detached = rustix::process::setsid().is_ok();
    let places = match ensemblr_protocol::places::places() {
        Ok(places) => places,
        Err(error) => return places_failed(&error),
    };
    init_logging(&places, product);
    let refusal_file = places.refusal_file();
    match run(places, detached, product) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %describe(&error), "the daemon stopped");
            let Some(refusal) = refusal(&error) else {
                return exit_code(&error);
            };
            // launchd's daemon has no parent to read its exit status: the
            // app reads the refusal from this file instead.
            if let Err(error) = write_refusal(&refusal_file, refusal) {
                tracing::warn!(%error, file = %refusal_file.display(), "couldn't write why the daemon stopped");
            }
            ExitCode::from(refusal.code())
        }
    }
}

/// The refusal that stopped the daemon, when a client can be told one.
fn refusal(error: &MainError) -> Option<StartRefusal> {
    match error {
        MainError::Runtime(_) | MainError::Signals(_) => None,
        MainError::Fake(_) | MainError::PortRange { .. } => Some(StartRefusal::Environment),
        MainError::Start(start) => match start {
            StartError::Forbidden { .. } => Some(StartRefusal::ForbiddenPlace),
            StartError::InUse { .. } => None,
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

fn run(places: Places, detached: bool, product: Product) -> Result<(), MainError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(MainError::Runtime)?;
    let served = runtime.block_on(serve(places, detached, product));
    // Dropping the runtime would wait for its blocking work however long it
    // takes, a store write the disk holds up included.
    runtime.shutdown_timeout(EXIT_GRACE);
    served
}

async fn serve(places: Places, detached: bool, product: Product) -> Result<(), MainError> {
    // Signals are set up before the socket, so no client can start
    // anything that a signal would then leave running.
    let mut terminate = signal(SignalKind::terminate()).map_err(MainError::Signals)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(MainError::Signals)?;
    if detached {
        // tokio's handler replaces SIGHUP's default for the rest of the
        // process, so a hangup no longer ends the daemon.
        drop(signal(SignalKind::hangup()).map_err(MainError::Signals)?);
    }
    let fake = fake_from_env_for(product.channel, |name| env::var_os(name))?;
    if fake.is_some() {
        tracing::info!("the fake Harness is on");
    }
    let integrations = integrations(fake.is_some(), product);
    let environment = product.channel.spec().environment;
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
    let refusal_file = places.refusal_file();
    let base = Config::new(places);
    let harnesses = env::var_os(environment.harnesses).is_none_or(|value| value != "0");
    let isolation = if harnesses && fake.is_none() {
        Isolation::Installed
    } else {
        base.isolation.clone()
    };
    let config = Config {
        product,
        isolation,
        fake,
        harnesses,
        integrations,
        // A launchd agent's PATH has neither Homebrew nor Nix: without
        // them `gh` reads as missing on a Mac that has it.
        path: ensemblr_harness::with_install_directories(&base.path),
        ports,
        ..base
    };
    let daemon = match Daemon::start(config).await {
        Ok(daemon) => daemon,
        Err(StartError::InUse { socket }) => {
            // Two clients started a daemon at once: the other one serves
            // them both.
            tracing::info!(socket = %socket.display(), "another daemon is running; leaving it be");
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    // This start is good: a refusal left by an earlier one no longer holds.
    if let Err(error) = clear_refusal(&refusal_file) {
        tracing::warn!(%error, file = %refusal_file.display(), "couldn't clear an old refusal");
    }
    tokio::select! {
        _ = terminate.recv() => tracing::info!("SIGTERM"),
        _ = interrupt.recv() => tracing::info!("SIGINT"),
        () = daemon.stopped() => {}
    }
    daemon.shutdown().await;
    Ok(())
}

/// Where phase 14's services are: the real ones, but under the fake switch,
/// where secrets stay in memory and Linear is the bench's fake or none.
fn integrations(fake: bool, product: Product) -> IntegrationsConfig {
    if !fake {
        return IntegrationsConfig::production();
    }
    let environment = product.channel.spec().environment;
    let linear = env::var(environment.fake_linear).ok().map(|base| {
        let client = env::var(environment.fake_linear_client).unwrap_or_default();
        ensemblr_linear::Endpoints::local(&base, &client)
    });
    IntegrationsConfig {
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
    ExitCode::from(StartRefusal::Places.code())
}

/// Sets up logging: to the file [`LOG_FILE`] names, else the journal under
/// systemd, else `places.log_file()`, with stderr when a file can't be
/// opened.
fn init_logging(places: &Places, product: Product) {
    let environment = product.channel.spec().environment;
    let filter = env::var(environment.log)
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    let named = env::var_os(environment.log_file).and_then(|value| {
        let path = log_file_path(&value, env::var_os("HOME").as_deref().map(Path::new));
        if path.is_none() {
            eprintln!(
                "{} isn't an absolute path or one under ~/; ignoring it",
                environment.log_file
            );
        }
        path
    });
    // systemd sets JOURNAL_STREAM for a unit whose output goes to the
    // journal; write structured entries there instead of plain lines.
    if named.is_none() && env::var_os("JOURNAL_STREAM").is_some() {
        match tracing_journald::layer() {
            Ok(journald) => {
                tracing_subscriber::registry()
                    .with(
                        journald
                            .with_syslog_identifier(format!(
                                "{}-daemon",
                                product.channel.spec().service_name
                            ))
                            .with_filter(filter),
                    )
                    .init();
                return;
            }
            Err(error) => eprintln!("couldn't reach the journal: {error}"),
        }
    }
    let file = named.unwrap_or_else(|| places.log_file());
    if let Err(error) = append_output_to(&file) {
        eprintln!(
            "couldn't open {}, logging to stderr: {error}",
            file.display()
        );
    }
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
        .init();
}

/// The file [`LOG_FILE`] names: an absolute path, or one that starts with
/// `~/`, under `home`.
fn log_file_path(value: &OsStr, home: Option<&Path>) -> Option<PathBuf> {
    let path = Path::new(value);
    let Ok(rest) = path.strip_prefix("~") else {
        return path.is_absolute().then(|| path.to_path_buf());
    };
    // `~` alone names no file.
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

    use super::log_file_path;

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
