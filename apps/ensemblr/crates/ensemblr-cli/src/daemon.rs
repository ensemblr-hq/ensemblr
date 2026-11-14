//! `ensemblr daemon start|stop|logs`: each opens its own connection, or
//! none.

use std::fs::File;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

use clap::Subcommand;
use ensemblr_client::{Client, ClientError, places};
use ensemblr_core::product::Product;
use tokio::time::{Instant, sleep, timeout_at};

use crate::render::visible;
use crate::{CliError, Target};

/// How long `daemon stop` waits for the daemon to remove its socket.
const STOP_PATIENCE: Duration = Duration::from_secs(15);

/// How often it looks meanwhile.
const STOP_CHECK: Duration = Duration::from_millis(20);

/// What to do with the daemon.
#[derive(Debug, Subcommand)]
pub(crate) enum DaemonCommand {
    /// Start the daemon unless it is running, and say which one runs.
    Start,
    /// Stop the daemon. The next `ensemblr` command starts it again.
    Stop,
    /// Print the daemon's log.
    Logs {
        /// Keep printing what it logs from now on.
        #[arg(long)]
        follow: bool,
    },
}

/// `daemon start`: connects, starting the daemon when needed, and says
/// which one runs.
pub(crate) async fn start(target: &Target) -> Result<(), CliError> {
    let client = target.connect().await?;
    let status = client.status().await?;
    eprintln!(
        "The daemon is running: version {}, process {}, socket {}.",
        visible(&status.version),
        status.pid,
        visible(&status.places.socket.display().to_string())
    );
    Ok(())
}

/// `daemon stop`: asks the daemon to stop, and waits until its socket is
/// gone, so a daemon started next doesn't find it still there.
pub(crate) async fn stop(target: &Target) -> Result<(), CliError> {
    let client = match Client::connect(target.socket()?, crate::CLIENT_NAME).await {
        Ok(client) => client,
        Err(ClientError::Unreachable { .. }) => {
            eprintln!("The daemon isn't running.");
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    let deadline = Instant::now() + STOP_PATIENCE;
    let stopped = timeout_at(deadline, client.stop()).await;
    if let Ok(stopped) = stopped {
        stopped?;
    }
    while client.socket().is_some_and(exists) {
        if Instant::now() >= deadline {
            eprintln!("The daemon is stopping; its socket is still there.");
            return Ok(());
        }
        sleep(STOP_CHECK).await;
    }
    eprintln!("Stopped the daemon.");
    Ok(())
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// `daemon logs`: prints the daemon's log file, or follows it with `tail`.
pub(crate) fn logs(follow: bool) -> Result<ExitCode, CliError> {
    let log = places::places()?.log_file();
    if follow {
        let status = Command::new("tail")
            .arg("-F")
            .arg(&log)
            .status()
            .map_err(CliError::Tail)?;
        return Ok(if status.success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    let mut file = match File::open(&log) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let unit = format!(
                "{}-daemon.service",
                Product::built().channel.spec().service_name
            );
            eprintln!(
                "There is no log at {} yet. Under systemd the daemon logs to the journal: \
                 `journalctl --user --unit {}`.",
                visible(&log.display().to_string()),
                visible(&unit)
            );
            return Ok(ExitCode::SUCCESS);
        }
        Err(source) => return Err(CliError::Path { path: log, source }),
    };
    match io::copy(&mut file, &mut io::stdout().lock()) {
        Ok(_) => Ok(ExitCode::SUCCESS),
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(ExitCode::SUCCESS),
        Err(error) => Err(CliError::Output(error)),
    }
}
