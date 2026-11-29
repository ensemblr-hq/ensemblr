//! The watchdog: a process that outlives the old daemon, waits for the new
//! one to clear the marker and swaps the old copy back if it doesn't
//! (ADR 0220).
//!
//! The daemon starts it from the original installed copy through a hidden
//! subcommand, after arming the transaction and before committing it. The
//! watchdog acknowledges the matching marker before the commit can proceed.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::UpdateError;
use crate::layout::Layout;
use crate::marker;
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
    pub restart: Vec<OsString>,
}

/// What a watchdog fails with.
#[derive(Debug, thiserror::Error)]
pub enum WatchdogError {
    /// The program is outside the original install or the paths are relative.
    #[error("watchdog requires absolute paths and a program from the original install")]
    InvalidProgram,
    /// systemd cannot carry a non-UTF-8 argument in its D-Bus request.
    #[cfg(target_os = "linux")]
    #[error("systemd cannot start a watchdog with non-UTF-8 paths or arguments")]
    NonUtf8SystemdArgument,
    /// The arguments aren't the ones [`WatchdogArgs::to_args`] writes.
    #[error("bad watchdog arguments: {0}")]
    Args(String),
    /// The marker or the lock couldn't be used.
    #[error("staging folder: {0}")]
    Io(#[from] io::Error),
    /// The old copy couldn't be put back.
    #[error(transparent)]
    Rollback(#[from] UpdateError),
}

impl WatchdogArgs {
    /// The arguments to give the watchdog, to follow the hidden subcommand's
    /// name.
    #[must_use]
    pub fn to_args(&self) -> Vec<OsString> {
        let mut args = vec![
            "--staging".into(),
            self.staging.as_os_str().to_owned(),
            "--install-path".into(),
            self.install_path.as_os_str().to_owned(),
            "--id".into(),
            self.id.clone().into(),
            "--deadline-secs".into(),
            self.deadline.as_secs().to_string().into(),
            "--".into(),
        ];
        args.extend(self.restart.iter().cloned());
        args
    }

    /// Reads the argument values without converting native paths to UTF-8.
    ///
    /// # Errors
    ///
    /// An option is unknown, missing, malformed or uses a relative path.
    pub fn parse<I: IntoIterator<Item = OsString>>(args: I) -> Result<Self, WatchdogError> {
        let mut args = args.into_iter();
        let (mut staging, mut install_path, mut id) = (None, None, None);
        let mut deadline = DEFAULT_DEADLINE;
        let mut restart = Vec::new();
        while let Some(option) = args.next() {
            if option == "--" {
                restart = args.by_ref().collect();
                break;
            }
            let value = args.next().ok_or_else(|| {
                WatchdogError::Args(format!("{} needs a value", option.to_string_lossy()))
            })?;
            match option.to_str() {
                Some("--staging") => staging = Some(PathBuf::from(value)),
                Some("--install-path") => install_path = Some(PathBuf::from(value)),
                Some("--id") => {
                    id = Some(
                        value
                            .into_string()
                            .map_err(|_| WatchdogError::Args("--id must be UTF-8".to_owned()))?,
                    );
                }
                Some("--deadline-secs") => {
                    let seconds = value
                        .to_str()
                        .and_then(|value| value.parse().ok())
                        .ok_or_else(|| {
                            WatchdogError::Args(
                                "--deadline-secs must be a number of seconds".to_owned(),
                            )
                        })?;
                    deadline = Duration::from_secs(seconds);
                }
                _ => {
                    return Err(WatchdogError::Args(format!(
                        "unknown option {}",
                        option.to_string_lossy()
                    )));
                }
            }
        }
        let required_path = |path: Option<PathBuf>, name: &str| {
            path.filter(|path| path.is_absolute())
                .ok_or_else(|| WatchdogError::Args(format!("{name} must be an absolute path")))
        };
        Ok(Self {
            staging: required_path(staging, "--staging")?,
            install_path: required_path(install_path, "--install-path")?,
            id: id.ok_or_else(|| WatchdogError::Args("--id is missing".to_owned()))?,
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
pub fn run<I: IntoIterator<Item = OsString>>(args: I) -> Result<Outcome, WatchdogError> {
    watch(&WatchdogArgs::parse(args)?)
}

/// Acknowledges and watches the matching transaction. A confirmed install
/// keeps the new copy. At the deadline the watchdog settles the marker and
/// restarts after a rollback.
///
/// # Errors
///
/// The staging lock, marker, acknowledgment or rollback failed.
pub fn watch(args: &WatchdogArgs) -> Result<Outcome, WatchdogError> {
    watch_with(args, &WallClock::new())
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
pub(crate) struct WallClock {
    started: Instant,
}

impl WallClock {
    /// Creates a clock starting at the current monotonic instant.
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }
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
    let mut observed: Option<(marker::Marker, File)> = None;
    loop {
        let lock = layout.lock()?;
        let Some(current) = marker::read(&layout.marker())? else {
            return Ok(
                if observed.is_some_and(|(marker, _)| marker.is_new_copy(layout.install_path())) {
                    Outcome::Confirmed
                } else {
                    Outcome::Aborted
                },
            );
        };
        if current.id != args.id {
            return Ok(Outcome::Superseded);
        }
        if clock.elapsed() >= args.deadline {
            let outcome = transaction::settle(&layout, &current, &lock)?;
            drop(lock);
            drop(observed);
            return Ok(restarted(outcome, &args.restart));
        }
        if observed.is_none() {
            let liveness = match lock_liveness(&layout) {
                Ok(file) => file,
                Err(TryLockError::WouldBlock) => {
                    drop(lock);
                    clock.wait();
                    continue;
                }
                Err(TryLockError::Error(error)) => return Err(error.into()),
            };
            fs::write(layout.watchdog_ack(), current.id.as_bytes())?;
            observed = Some((current, liveness));
        }
        drop(lock);
        clock.wait();
    }
}

/// Takes the watchdog's process-lifetime lock for `layout`.
pub(crate) fn lock_liveness(layout: &Layout) -> Result<File, TryLockError> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(layout.watchdog_liveness())
        .map_err(TryLockError::Error)?;
    file.try_lock()?;
    Ok(file)
}

/// Checks that the watchdog acknowledged `id` and still holds its lock.
pub(crate) fn acknowledged(layout: &Layout, id: &str) -> io::Result<bool> {
    match fs::read(layout.watchdog_ack()) {
        Ok(bytes) if bytes == id.as_bytes() => {}
        Ok(_) => return Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    }
    match lock_liveness(layout) {
        Err(TryLockError::WouldBlock) => Ok(true),
        Ok(_) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Runs the restart command after a rollback and says whether it worked;
/// any other outcome passes through.
#[must_use]
pub fn restarted(outcome: Outcome, restart: &[OsString]) -> Outcome {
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
/// Start it before commit from the original install: the `$APPIMAGE` file
/// on Linux, or the installed bundle's daemon binary on macOS. The exchange
/// preserves the open executable inode. The AppImage gets its own FUSE mount.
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
) -> Result<(), WatchdogError> {
    spawn_with_appimage_mode(program, leading, args, None)
}

/// Starts the watchdog with the optional Linux AppImage extraction flag.
///
/// # Errors
///
/// As in [`spawn`]. Under systemd the flag must be representable as UTF-8.
pub(crate) fn spawn_with_appimage_mode<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
    extract_and_run: Option<&OsStr>,
) -> Result<(), WatchdogError> {
    let program = original_program(program, args)?;
    #[cfg(target_os = "linux")]
    if under_systemd() && extract_and_run.is_some_and(|mode| mode.to_str().is_none()) {
        return Err(WatchdogError::NonUtf8SystemdArgument);
    }
    #[cfg(target_os = "linux")]
    if extract_and_run.is_none_or(|mode| mode.to_str().is_some())
        && systemd_route(&program, leading, args, under_systemd())?
    {
        let started = systemd_run_command(&program, leading, args, extract_and_run)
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
                ))
                .into());
            }
            Ok(_) | Err(_) => {}
        }
    }
    Ok(spawn_direct(&program, leading, args, extract_and_run)?)
}

/// Resolves `program` and checks it belongs to the original installed copy.
fn original_program(program: &Path, args: &WatchdogArgs) -> Result<PathBuf, WatchdogError> {
    if !program.is_absolute() || !args.staging.is_absolute() || !args.install_path.is_absolute() {
        return Err(WatchdogError::InvalidProgram);
    }
    let program = fs::canonicalize(program)?;
    let install = fs::canonicalize(&args.install_path)?;
    #[cfg(target_os = "linux")]
    let valid = program == install;
    #[cfg(target_os = "macos")]
    let valid = program.parent() == Some(install.join("Contents/MacOS").as_path());
    if !valid || !program.is_file() {
        return Err(WatchdogError::InvalidProgram);
    }
    Ok(program)
}

/// Chooses systemd when it can represent all arguments. Under systemd a
/// direct child would share the daemon's cgroup, so surface the error instead.
#[cfg(target_os = "linux")]
fn systemd_route<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
    required: bool,
) -> Result<bool, WatchdogError> {
    match systemd_arguments(program, leading, args) {
        Ok(()) => Ok(true),
        Err(error) if required => Err(error),
        Err(_) => Ok(false),
    }
}

/// Checks that systemd can pass the program and arguments over D-Bus.
#[cfg(target_os = "linux")]
fn systemd_arguments<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
) -> Result<(), WatchdogError> {
    let utf8 = program.to_str().is_some()
        && leading.iter().all(|arg| arg.as_ref().to_str().is_some())
        && args.to_args().iter().all(|arg| arg.to_str().is_some());
    utf8.then_some(())
        .ok_or(WatchdogError::NonUtf8SystemdArgument)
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
    extract_and_run: Option<&OsStr>,
) -> Command {
    let mut command = Command::new("systemd-run");
    command
        .args(["--user", "--collect", "--quiet", "--property=Type=exec"])
        .arg(format!(
            "--unit=ensemblr-update-watchdog-{}",
            unit_suffix(&args.id)
        ));
    if let Some(mode) = extract_and_run {
        let mut setting = OsString::from("--setenv=APPIMAGE_EXTRACT_AND_RUN=");
        setting.push(mode);
        command.arg(setting);
        if preserves_extraction() {
            command.arg("--setenv=NO_CLEANUP=1");
        }
    }
    command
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

/// Whether the packaged launcher asked to keep the extraction directory.
fn preserves_extraction() -> bool {
    std::env::var_os("NO_CLEANUP").is_some_and(|flag| flag == "1")
}

/// Starts the watchdog in its own process group, with no input or output.
fn spawn_direct<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
    extract_and_run: Option<&OsStr>,
) -> io::Result<()> {
    use std::os::unix::process::CommandExt;
    let mut command = Command::new(program);
    if let Some(mode) = extract_and_run {
        command.env("APPIMAGE_EXTRACT_AND_RUN", mode);
        if preserves_extraction() {
            command.env("NO_CLEANUP", "1");
        }
    }
    command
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
