//! `ensemblr daemon start|stop|logs`: each opens its own connection, or
//! none.

use std::fs::{File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

use clap::Subcommand;
use ensemblr_client::{Client, ClientError, places};
use ensemblr_core::paths::socket_lock_path;
use ensemblr_core::product::Product;
use tokio::time::{Instant, sleep, timeout_at};

use crate::render::visible;
use crate::{CliError, Target};

mod pipe;

/// The name `daemon pipe` gives itself in the daemon's log.
const PIPE_CLIENT_NAME: &str = "ensemblr daemon pipe";

/// How long `daemon stop` waits for the daemon to release its socket lock.
const STOP_PATIENCE: Duration = Duration::from_secs(30);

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
    /// Join this process's stdin and stdout to the daemon's socket, starting
    /// the daemon first. The app runs this over `ssh` to reach an
    /// Environment on this Machine; there is no reason to run it by hand.
    Pipe,
}

/// `daemon pipe`.
pub(crate) async fn pipe() -> Result<ExitCode, CliError> {
    pipe::run().await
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

/// Asks the daemon at `target` to stop and waits for its socket lock to be free.
pub(crate) async fn stop(target: &Target) -> Result<(), CliError> {
    let socket = target.socket()?;
    let lock = socket_lock_path(&socket);
    let deadline = Instant::now() + STOP_PATIENCE;
    let running = match Client::connect(&socket, crate::CLIENT_NAME).await {
        Ok(client) => {
            if let Ok(stopped) = timeout_at(deadline, client.stop()).await {
                stopped?;
            }
            true
        }
        Err(ClientError::Unreachable { .. }) => false,
        Err(error) => return Err(error.into()),
    };
    wait_for_unlock(&lock, deadline).await?;
    if running {
        eprintln!("Stopped the daemon.");
    } else {
        eprintln!("The daemon isn't running.");
    }
    Ok(())
}

/// Polls the daemon's existing lock file at `path` until it is free or the deadline passes.
async fn wait_for_unlock(path: &Path, deadline: Instant) -> Result<(), CliError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(CliError::Path {
                path: path.to_owned(),
                source,
            });
        }
    };
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(source)) => {
                return Err(CliError::Path {
                    path: path.to_owned(),
                    source,
                });
            }
        }
        if Instant::now() >= deadline {
            return Err(CliError::Failed(
                "The daemon is still stopping and holds its socket lock.".to_owned(),
            ));
        }
        sleep(STOP_CHECK).await;
    }
}

/// `daemon logs`: prints the daemon's log file, or follows it with `tail`.
/// With `--socket`, asks that daemon for its last lines instead: its log
/// may be on another Machine.
pub(crate) async fn logs(target: &Target, follow: bool) -> Result<ExitCode, CliError> {
    if target.has_socket() {
        if follow {
            return Err(CliError::Usage(
                "`daemon logs --follow` can't follow a daemon through `--socket`".to_owned(),
            ));
        }
        let client = target.connect().await?;
        let (lines, journal) = client.log_tail(200).await?;
        if journal {
            eprintln!("These lines come from the system's journal.");
        }
        crate::out(
            &lines
                .iter()
                .fold(String::new(), |text, line| text + line + "\n"),
        )?;
        return Ok(ExitCode::SUCCESS);
    }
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
            let unit = if Product::built().is_release_build() && !places::overridden() {
                "ensemblr-daemon.service"
            } else {
                "ensemblr-local-daemon.service"
            };
            eprintln!(
                "There is no log at {} yet. Under systemd the daemon logs to the journal: \
                 `journalctl --user --unit {}`.",
                visible(&log.display().to_string()),
                visible(unit)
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

#[cfg(test)]
mod tests {
    use super::{CliError, File, Instant, wait_for_unlock};
    use std::time::Duration;

    #[tokio::test]
    async fn stop_times_out_while_the_socket_lock_is_held() {
        let temp = tempfile::NamedTempFile::new().unwrap();
        let held = File::open(temp.path()).unwrap();
        held.try_lock().unwrap();
        let error = wait_for_unlock(temp.path(), Instant::now())
            .await
            .unwrap_err();
        assert!(matches!(error, CliError::Failed(_)));
        drop(held);
        wait_for_unlock(temp.path(), Instant::now() + Duration::from_secs(1))
            .await
            .unwrap();
    }
}
