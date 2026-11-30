//! Starts the staged daemon for its self-check and replaces this process in place.

use std::ffi::OsString;
use std::io::{self, Read as _};
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};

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

    /// Runs the check and returns its report from a bounded pipe.
    /// On timeout, kills and reaps the child created by this call.
    pub(super) fn self_check(&self) -> io::Result<Vec<u8>> {
        self.self_check_for(SELF_CHECK_TIMEOUT)
    }

    /// Captures the report, bounding execution by `limit`.
    fn self_check_for(&self, limit: Duration) -> io::Result<Vec<u8>> {
        let (output, input) = io::pipe().map_err(setup_error)?;
        let flags = fcntl_getfl(&output).map_err(|error| setup_error(error.into()))?;
        fcntl_setfl(&output, flags | OFlags::NONBLOCK)
            .map_err(|error| setup_error(error.into()))?;
        let mut child = self
            .command(["--update-self-check".into()])
            .stdin(Stdio::null())
            .stdout(input)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| {
                if crate::inspect::bad_executable(&error) {
                    error
                } else {
                    setup_error(error)
                }
            })?;
        let result = capture_report(&mut child, output, limit);
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result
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

/// Drains `output` while `child` runs, returning its report within `limit`.
fn capture_report(
    child: &mut Child,
    output: io::PipeReader,
    limit: Duration,
) -> io::Result<Vec<u8>> {
    let start = Instant::now();
    let mut output = output.take(MAX_REPORT + 1);
    let mut report = Vec::new();
    loop {
        let status = child.try_wait().map_err(setup_error)?;
        match output.read_to_end(&mut report) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(setup_error(error)),
        }
        if report.len() as u64 > MAX_REPORT {
            return Err(setup_error(io::Error::other(
                "daemon self-check report is too large",
            )));
        }
        if let Some(status) = status {
            return if status.success() {
                Ok(report)
            } else {
                Err(io::Error::other(format!(
                    "daemon self-check exited with {status}"
                )))
            };
        }
        if start.elapsed() >= limit {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(20).min(limit.saturating_sub(start.elapsed())));
    }
}

/// Preserves a local self-check setup error separately from the checked copy's result.
pub(super) fn setup_error(error: io::Error) -> io::Error {
    io::Error::other(crate::inspect::CheckSetup(error))
}
