//! Starts the staged daemon for its self-check and replaces this process in place.

use std::ffi::OsString;
use std::io::{self, Read as _, Seek as _};
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::layout::PrivateDir;

#[cfg(test)]
mod tests;

/// Longest a staged daemon may take to report its version and store formats.
const SELF_CHECK_TIMEOUT: Duration = Duration::from_secs(15);
/// Maximum self-check report size.
const MAX_REPORT: u64 = 8192;

/// The executable and entry mode of one packaged daemon.
#[derive(Debug, Clone)]
pub(super) enum Launch {
    Binary(PathBuf),
    Image(PathBuf),
}

impl Launch {
    /// Builds the command with `arguments` after the daemon entry mode, if any.
    fn command(&self, arguments: impl IntoIterator<Item = OsString>) -> Command {
        let mut command = match self {
            Self::Binary(path) => Command::new(path),
            Self::Image(path) => {
                let mut command = Command::new(path);
                ensemblr_base::appimage::scrub(&mut command);
                command.args(["daemon", "--"]);
                command
            }
        };
        command.args(arguments);
        command
    }

    /// Runs the check with private output in `staging` and returns its report.
    /// On timeout, kills and reaps the child created by this call.
    pub(super) fn self_check(&self, staging: &PrivateDir) -> io::Result<Vec<u8>> {
        self.self_check_for(staging, SELF_CHECK_TIMEOUT)
    }

    /// Captures the report, bounding execution by `limit`.
    fn self_check_for(&self, staging: &PrivateDir, limit: Duration) -> io::Result<Vec<u8>> {
        let mut output = staging.temporary().map_err(setup_error)?;
        let mut child = self
            .command(["--update-self-check".into()])
            .stdin(Stdio::null())
            .stdout(output.try_clone().map_err(setup_error)?)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| {
                if crate::inspect::bad_executable(&error) {
                    error
                } else {
                    setup_error(error)
                }
            })?;
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() < limit => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                result => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(result
                        .err()
                        .map_or_else(|| io::ErrorKind::TimedOut.into(), setup_error));
                }
            }
        };
        if !status.success() {
            return Err(io::Error::other(format!(
                "daemon self-check exited with {status}"
            )));
        }
        output.rewind().map_err(setup_error)?;
        let mut report = Vec::new();
        output
            .take(MAX_REPORT + 1)
            .read_to_end(&mut report)
            .map_err(setup_error)?;
        if report.len() as u64 > MAX_REPORT {
            return Err(io::Error::other(
                "staged daemon self-check report is too large",
            ));
        }
        Ok(report)
    }

    /// Replaces the daemon, retaining its original flags. Returns only on error.
    ///
    /// No descriptor above stderr is passed intentionally. The AppImage runtime
    /// leaves its keepalive pipe open. Marking it close-on-exec preserves the
    /// current mount if exec fails.
    pub(super) fn exec(&self) -> io::Error {
        close_fds::set_fds_cloexec_threadsafe(3, &[]);
        self.command(std::env::args_os().skip(1)).exec()
    }
}

/// Preserves a local self-check setup error separately from the checked copy's result.
pub(super) fn setup_error(error: io::Error) -> io::Error {
    io::Error::other(crate::inspect::CheckSetup(error))
}
