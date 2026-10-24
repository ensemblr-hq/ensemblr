//! Starting the daemon when no socket answers (phase 4 plan §4.3).
//!
//! The client spawns the daemon with no arguments and its standard streams
//! on `/dev/null`, and with this process's environment minus every
//! `ENSEMBLR_*` variable but Ensemblr Next's own (ADR 0106): Ensemblr 0.2
//! sets them in every terminal, its control token among them. The daemon
//! calls `setsid` itself, so it outlives the client. Two clients racing
//! start two daemons; the one that loses the socket exits 0, and both
//! clients connect to the winner.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_core::env::{is_inherited_ensemblr, is_ours};
use ensemblr_core::paths::{self, Places};
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep};

use crate::client::Client;
use crate::error::ClientError;

/// The daemon's program name.
const DAEMON: &str = "ensemblr-daemon";

/// How long a client waits for a daemon it started to answer. ADR 0108's
/// budget is 200 ms; this is the limit past which something is wrong.
const START_PATIENCE: Duration = Duration::from_secs(3);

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
    tracing::debug!(program = %daemon.display(), "starting the daemon");
    let mut child = spawn(places, daemon)?;
    let deadline = Instant::now() + START_PATIENCE;
    loop {
        sleep(START_RETRY).await;
        match Client::connect(&places.socket, name).await {
            Err(ClientError::Unreachable { source, .. }) if is_absent(&source) => {}
            connected => return connected,
        }
        // Exiting 0 is losing the race to another daemon, which will
        // answer; anything else is a daemon that can't run.
        if let Ok(Some(status)) = child.try_wait()
            && !status.success()
        {
            return Err(ClientError::DaemonFailed {
                status: status.code(),
                log: places.log_file(),
            });
        }
        if Instant::now() >= deadline {
            return Err(ClientError::NotReady {
                socket: places.socket.clone(),
                log: places.log_file(),
            });
        }
    }
}

/// Whether a failed connect means no daemon is there: no socket, or a
/// socket nobody listens on.
fn is_absent(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::NotFound | ErrorKind::ConnectionRefused
    )
}

/// Starts `daemon`, detached from this process's standard streams. The
/// child isn't waited for; tokio reaps it if it exits first.
fn spawn(places: &Places, daemon: &Path) -> Result<Child, ClientError> {
    let mut command = Command::new(daemon);
    for (name, _) in std::env::vars_os() {
        if is_inherited_ensemblr(&name) && !is_ours(&name) {
            command.env_remove(name);
        }
    }
    command
        // Its standard error isn't the journal, whatever this process's is.
        .env_remove("JOURNAL_STREAM")
        .env(paths::ROOT, &places.root)
        .env(paths::CONFIG_DIR, &places.config_dir)
        .env(paths::DATA_DIR, &places.data_dir)
        .env(paths::SOCKET, &places.socket)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.spawn().map_err(|source| ClientError::Spawn {
        program: daemon.to_owned(),
        source,
    })
}
