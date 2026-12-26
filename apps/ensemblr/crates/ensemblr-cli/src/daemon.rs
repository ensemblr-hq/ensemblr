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
use tokio::time::{Instant, sleep, timeout, timeout_at};

use crate::render::visible;
use crate::{CliError, Target};

mod pipe;

/// The name `daemon pipe` gives itself in the daemon's log.
const PIPE_CLIENT_NAME: &str = "ensemblr daemon pipe";

/// How long `daemon stop` waits for the daemon to release its socket lock.
const STOP_PATIENCE: Duration = Duration::from_secs(30);

/// How long the diagnostic reconnect can wait for a daemon to answer.
const STOP_RECONNECT: Duration = Duration::from_secs(1);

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
/// A replacement can take the lock between polls, and a successful probe
/// briefly holds the lock itself.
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
    if !wait_for_unlock(&lock, deadline).await? {
        let answering = timeout(STOP_RECONNECT, Client::connect(&socket, crate::CLIENT_NAME))
            .await
            .is_ok_and(|connected| connected.is_ok());
        let message = if answering {
            "A daemon is running on this socket."
        } else {
            "The daemon's socket lock is still held."
        };
        return Err(CliError::Failed(message.to_owned()));
    }
    if running {
        eprintln!("Stopped the daemon.");
    } else {
        eprintln!("The daemon isn't running.");
    }
    Ok(())
}

/// Polls the existing lock at `path`. Returns whether it was free by `deadline`.
async fn wait_for_unlock(path: &Path, deadline: Instant) -> Result<bool, CliError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(true),
        Err(source) => {
            return Err(CliError::Path {
                path: path.to_owned(),
                source,
            });
        }
    };
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(true),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(source)) => {
                return Err(CliError::Path {
                    path: path.to_owned(),
                    source,
                });
            }
        }
        if Instant::now() >= deadline {
            return Ok(false);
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
    use super::{File, Instant, wait_for_unlock};
    use std::time::Duration;

    #[tokio::test]
    async fn stop_times_out_while_the_socket_lock_is_held() {
        let temp = tempfile::NamedTempFile::new().unwrap();
        let held = File::open(temp.path()).unwrap();
        held.try_lock().unwrap();
        assert!(!wait_for_unlock(temp.path(), Instant::now()).await.unwrap());
        drop(held);
        assert!(
            wait_for_unlock(temp.path(), Instant::now() + Duration::from_secs(60))
                .await
                .unwrap()
        );
    }
}
