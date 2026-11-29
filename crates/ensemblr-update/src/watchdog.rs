//! The watchdog: a process that outlives the old daemon, waits for the new
//! one to clear the marker and swaps the old copy back if it doesn't
//! (ADR 0220).
//!
//! The daemon starts it from its own running binary through a hidden
//! subcommand, after [`Updater::begin_install`](crate::Updater::begin_install)
//! and before [`PendingInstall::commit`](crate::PendingInstall::commit), so
//! that a swap is never in flight without a watchdog. The new daemon clears
//! the marker with [`Updater::confirm_started`](crate::Updater::confirm_started)
//! once it answers.

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::layout::Layout;
use crate::marker;
use crate::swap::SwapError;
use crate::transaction;
pub use crate::transaction::Outcome;

/// How long the new daemon has to clear the marker.
pub const DEFAULT_DEADLINE: Duration = Duration::from_secs(60);

/// How often the watchdog looks at the marker.
const POLL: Duration = Duration::from_millis(250);

/// What the watchdog does, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogArgs {
    /// The staging folder.
    pub staging: PathBuf,
    /// The install path the new copy goes to.
    pub install_path: PathBuf,
    /// The id of the install this watchdog guards. A marker with another id
    /// is a later install's, and is left alone.
    pub id: String,
    /// How long to wait for the marker to go.
    pub deadline: Duration,
    /// The command that restarts the daemon from the restored copy, program
    /// first: `launchctl kickstart …` or `systemctl --user restart …`. Empty
    /// runs nothing.
    pub restart: Vec<String>,
}

/// What a watchdog fails with.
#[derive(Debug, thiserror::Error)]
pub enum WatchdogError {
    /// The arguments aren't the ones [`WatchdogArgs::to_args`] writes.
    #[error("bad watchdog arguments: {0}")]
    Args(String),
    /// The marker or the lock couldn't be used.
    #[error("staging folder: {0}")]
    Io(#[from] io::Error),
    /// The old copy couldn't be put back.
    #[error(transparent)]
    Rollback(#[from] SwapError),
}

impl WatchdogArgs {
    /// The arguments to give the watchdog, to follow the hidden subcommand's
    /// name.
    #[must_use]
    pub fn to_args(&self) -> Vec<String> {
        let path = |path: &Path| path.to_string_lossy().into_owned();
        let mut args = vec![
            "--staging".to_owned(),
            path(&self.staging),
            "--install-path".to_owned(),
            path(&self.install_path),
            "--id".to_owned(),
            self.id.clone(),
            "--deadline-secs".to_owned(),
            self.deadline.as_secs().to_string(),
            "--".to_owned(),
        ];
        args.extend(self.restart.iter().cloned());
        args
    }

    /// Reads what [`WatchdogArgs::to_args`] wrote.
    ///
    /// # Errors
    ///
    /// [`WatchdogError::Args`] for an unknown option, a missing value or a
    /// missing option.
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Self, WatchdogError> {
        let mut args = args.into_iter();
        let (mut staging, mut install_path, mut id) = (None, None, None);
        let mut deadline = DEFAULT_DEADLINE;
        let mut restart = Vec::new();
        while let Some(option) = args.next() {
            if option == "--" {
                restart = args.by_ref().collect();
                break;
            }
            let value = args
                .next()
                .ok_or_else(|| WatchdogError::Args(format!("{option} needs a value")))?;
            match option.as_str() {
                "--staging" => staging = Some(PathBuf::from(value)),
                "--install-path" => install_path = Some(PathBuf::from(value)),
                "--id" => id = Some(value),
                "--deadline-secs" => {
                    let seconds = value.parse().map_err(|_| {
                        WatchdogError::Args(format!("`{value}` is not a number of seconds"))
                    })?;
                    deadline = Duration::from_secs(seconds);
                }
                other => return Err(WatchdogError::Args(format!("unknown option {other}"))),
            }
        }
        let missing = |name: &str| WatchdogError::Args(format!("{name} is missing"));
        Ok(Self {
            staging: staging.ok_or_else(|| missing("--staging"))?,
            install_path: install_path.ok_or_else(|| missing("--install-path"))?,
            id: id.ok_or_else(|| missing("--id"))?,
            deadline,
            restart,
        })
    }
}

/// Runs the watchdog the arguments describe: the entry point a daemon's
/// hidden subcommand calls with what follows its name.
///
/// # Errors
///
/// [`WatchdogError::Args`] when the arguments don't parse, and whatever
/// [`watch`] fails with.
pub fn run<I: IntoIterator<Item = String>>(args: I) -> Result<Outcome, WatchdogError> {
    watch(&WatchdogArgs::parse(args)?)
}

/// Watches the install `args.id` names. When the marker is gone it is
/// confirmed, and the backup is deleted. When it is still there at the
/// deadline, the disk decides: a new copy at the install path, or an empty
/// one, is rolled back and the restart command runs; a swap that never
/// happened only loses its marker. Each look, and the rollback, happens under
/// the staging folder's lock, so a late confirm can't race it.
///
/// A marker that is gone before the watchdog starts counts as cleared: the
/// new daemon was quicker.
///
/// # Errors
///
/// [`WatchdogError::Rollback`] when the old copy can't be put back, and
/// [`WatchdogError::Io`] when the marker or the lock can't be used.
pub fn watch(args: &WatchdogArgs) -> Result<Outcome, WatchdogError> {
    watch_with(
        args,
        &WallClock {
            started: Instant::now(),
        },
    )
}

/// The time the watchdog keeps: how long it has waited, and how it waits
/// between two looks at the marker. Tests keep a virtual one.
pub(crate) trait Clock {
    /// How long the watchdog has been waiting.
    fn elapsed(&self) -> Duration;
    /// Waits until the next look at the marker.
    fn wait(&self);
}

/// The real clock.
struct WallClock {
    started: Instant,
}

impl Clock for WallClock {
    /// Time since the watchdog started.
    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Sleeps for [`POLL`].
    fn wait(&self) {
        thread::sleep(POLL);
    }
}

/// [`watch`] with the clock as a parameter.
pub(crate) fn watch_with(args: &WatchdogArgs, clock: &dyn Clock) -> Result<Outcome, WatchdogError> {
    let layout = Layout::new(&args.staging, &args.install_path)
        .ok_or_else(|| WatchdogError::Args("the install path has no file name".to_owned()))?;
    loop {
        let lock = layout.lock()?;
        match marker::read(&layout.marker())? {
            None => {
                transaction::drop_backup(&layout, &lock);
                return Ok(Outcome::Confirmed);
            }
            Some(marker) if marker.id != args.id => return Ok(Outcome::Superseded),
            Some(marker) if clock.elapsed() >= args.deadline => {
                let outcome = transaction::settle(&layout, &marker, &lock)?;
                drop(lock);
                return Ok(restarted(outcome, &args.restart));
            }
            Some(_) => {}
        }
        drop(lock);
        clock.wait();
    }
}

/// Runs the restart command after a rollback and says whether it worked;
/// any other outcome passes through.
#[must_use]
pub fn restarted(outcome: Outcome, restart: &[String]) -> Outcome {
    match outcome {
        Outcome::RolledBack { .. } => Outcome::RolledBack {
            restarted: transaction::run_restart(restart),
        },
        other => other,
    }
}

/// Starts the watchdog as a process of its own, so that it outlives the
/// daemon that starts it: `program` is the binary to run, `leading` the
/// arguments that reach the hidden subcommand, and `args` what follows it.
///
/// On Linux the process starts in a transient systemd user unit, so that
/// restarting the daemon's own unit doesn't kill it with the rest of the
/// unit's cgroup; the unit's type is `exec`, so success means the program
/// really started. When the daemon itself runs under systemd (`INVOCATION_ID`
/// is set) a failing `systemd-run` is an error, never a fallback, because a
/// watchdog in the daemon's own cgroup would die with it. Elsewhere, and on
/// a Linux session outside systemd, it starts in a process group of its own.
///
/// # Errors
///
/// The error of `systemd-run` or of starting `program`; on `Err` no watchdog
/// is running, and the caller must not commit the swap.
pub fn spawn<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let started = systemd_run_command(program, leading, args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output();
        match started {
            Ok(output) if output.status.success() => return Ok(()),
            failed if under_systemd() => {
                let reason = match failed {
                    Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
                    Err(error) => error.to_string(),
                };
                return Err(io::Error::other(format!(
                    "systemd-run couldn't start the watchdog: {reason}"
                )));
            }
            Ok(_) | Err(_) => {}
        }
    }
    spawn_direct(program, leading, args)
}

/// Whether this process runs as a systemd unit, which sets `INVOCATION_ID`.
#[cfg(target_os = "linux")]
fn under_systemd() -> bool {
    std::env::var_os("INVOCATION_ID").is_some()
}

/// The `systemd-run` command that starts the watchdog in a transient user
/// unit of type `exec`.
#[cfg(target_os = "linux")]
fn systemd_run_command<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
) -> Command {
    let mut command = Command::new("systemd-run");
    command
        .args(["--user", "--collect", "--quiet", "--property=Type=exec"])
        .arg(format!(
            "--unit=ensemblr-update-watchdog-{}",
            unit_suffix(&args.id)
        ))
        .arg("--")
        .arg(program)
        .args(leading)
        .args(args.to_args());
    command
}

/// The part of a transaction id a unit name may carry.
#[cfg(target_os = "linux")]
fn unit_suffix(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Starts the watchdog in its own process group, with no input or output.
fn spawn_direct<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
) -> io::Result<()> {
    use std::os::unix::process::CommandExt;
    Command::new(program)
        .args(leading)
        .args(args.to_args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests;
