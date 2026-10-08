//! `concierge-daemon`: the headless daemon (ADR 0003).
//!
//! Run by a systemd user unit on Linux. It finds the user's `claude`, keeps
//! its history, Project directories and every Task's Scratch under
//! `$XDG_DATA_HOME/concierge`, serves clients
//! on `$XDG_RUNTIME_DIR/concierge/daemon.sock` (or `CONCIERGE_SOCKET`) and
//! stops cleanly on SIGTERM or SIGINT.
//!
//! It logs to the journal when systemd started it, and to stderr otherwise.
//! `CONCIERGE_LOG` picks what gets logged, in `tracing`'s target syntax:
//! `info` (the default), `debug`, or `info,concierge_daemon=debug`.

use std::env;
use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use concierge_claude::Cli;
use concierge_daemon::{Config, Daemon, DesktopNotifier, StartError};
use concierge_protocol::{SocketPathError, default_socket_path};
use tokio::signal::unix::{SignalKind, signal};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

/// Why the daemon couldn't run.
#[derive(Debug, thiserror::Error)]
enum MainError {
    #[error(transparent)]
    Socket(#[from] SocketPathError),
    #[error("HOME isn't set")]
    NoHome,
    #[error("couldn't create {}", path.display())]
    DataDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Start(#[from] StartError),
    #[error("couldn't listen for signals")]
    Signals(#[source] io::Error),
}

#[tokio::main]
async fn main() -> ExitCode {
    init_logging();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %describe(&error), "the daemon stopped");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), MainError> {
    let socket = default_socket_path()?;
    let home = env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or(MainError::NoHome)?;
    let data = data_directory(&home);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&data)
        .map_err(|source| MainError::DataDirectory {
            path: data.clone(),
            source,
        })?;

    let cli = find_claude().await;
    let config = Config::new(socket, data, home, cli.clone())
        .with_notifier(Arc::new(DesktopNotifier::new()));
    // Signals are set up before the socket, so nothing can start a Task
    // that a signal would then leave running.
    let mut terminate = signal(SignalKind::terminate()).map_err(MainError::Signals)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(MainError::Signals)?;
    let daemon = Daemon::start(config)?;
    // Clients can connect while `claude` answers; the answer only goes to
    // the log.
    if let Some(cli) = cli {
        tokio::spawn(async move { check_claude(&cli).await });
    }
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
    daemon.shutdown().await;
    Ok(())
}

/// Logs the version of the user's `claude`, or why it couldn't be read.
async fn check_claude(cli: &Cli) {
    match cli.check_version().await {
        Ok(version) => {
            tracing::info!(program = %cli.program().display(), %version, "found claude");
        }
        Err(error) => {
            tracing::warn!(error = %describe(&error), "couldn't read claude's version");
        }
    }
}

/// The user's `claude`, or `None` when it isn't installed. The daemon runs
/// either way; a Task that needs `claude` says what's missing.
async fn find_claude() -> Option<Cli> {
    match Cli::locate().await {
        Ok(cli) => Some(cli),
        Err(error) => {
            tracing::error!(error = %describe(&error), "couldn't find claude; Tasks can't run until it's installed and the daemon restarts");
            None
        }
    }
}

/// `$XDG_DATA_HOME/concierge`, or `~/.local/share/concierge`.
fn data_directory(home: &Path) -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local").join("share"))
        .join("concierge")
}

fn init_logging() {
    let filter = env::var("CONCIERGE_LOG")
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    // systemd sets JOURNAL_STREAM for a unit whose output goes to the
    // journal; write structured entries there instead of plain lines.
    if env::var_os("JOURNAL_STREAM").is_some() {
        match tracing_journald::layer() {
            Ok(journald) => {
                tracing_subscriber::registry()
                    .with(
                        journald
                            .with_syslog_identifier("concierge-daemon".to_owned())
                            .with_filter(filter),
                    )
                    .init();
                return;
            }
            Err(error) => eprintln!("couldn't reach the journal, logging to stderr: {error}"),
        }
    }
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
        .init();
}

fn describe(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::data_directory;

    #[test]
    fn history_lives_under_the_users_data_directory() {
        let data = data_directory(Path::new("/home/user"));

        assert!(data.ends_with("concierge"));
        assert!(data.is_absolute());
    }
}
