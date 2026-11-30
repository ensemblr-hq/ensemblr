//! Starts the staged daemon for its self-check and replaces this process in place.

use std::ffi::OsString;
use std::io::{self, Read as _, Seek as _};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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
    pub(super) fn self_check(&self, staging: &Path) -> io::Result<Vec<u8>> {
        self.self_check_for(staging, SELF_CHECK_TIMEOUT)
    }

    /// Captures the report, bounding execution by `limit`.
    fn self_check_for(&self, staging: &Path, limit: Duration) -> io::Result<Vec<u8>> {
        let mut output = crate::layout::PrivateDir::open(staging, false)?.temporary()?;
        let mut child = self
            .command(["--update-self-check".into()])
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(Stdio::null())
            .spawn()?;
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
                        .unwrap_or_else(|| io::ErrorKind::TimedOut.into()));
                }
            }
        };
        if !status.success() {
            return Err(io::Error::other(format!(
                "daemon self-check exited with {status}"
            )));
        }
        output.rewind()?;
        let mut report = Vec::new();
        output.take(MAX_REPORT + 1).read_to_end(&mut report)?;
        if report.len() as u64 > MAX_REPORT {
            return Err(io::Error::other(
                "staged daemon self-check report is too large",
            ));
        }
        Ok(report)
    }

    /// Replaces the daemon, retaining its original flags. Returns only on error.
    pub(super) fn exec(&self) -> io::Error {
        self.command(std::env::args_os().skip(1)).exec()
    }
}
