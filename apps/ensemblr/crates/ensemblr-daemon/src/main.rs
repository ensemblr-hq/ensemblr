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
    if let Some(status) = ensemblr_update::daemon::watchdog_entry() {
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
    let detached =
        env::var_os("ENSEMBLR_UPDATE_SUPERVISED").is_some() || rustix::process::setsid().is_ok();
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
