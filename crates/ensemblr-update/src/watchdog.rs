//! The watchdog: a process that outlives the old daemon, waits for the new
//! one to clear the marker and swaps the old copy back if it doesn't
//! (ADR 0220).
//!
//! The old daemon starts it from the backup's own binary, through a hidden
//! subcommand, just before it exits. The new daemon clears the marker with
//! [`crate::marker::confirm`] once it answers.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::{marker, swap};

/// How long the new daemon has to clear the marker.
pub const DEFAULT_DEADLINE: Duration = Duration::from_secs(60);

/// How often the watchdog looks at the marker.
const POLL: Duration = Duration::from_millis(250);

/// What the watchdog does, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogArgs {
    /// The install path the new copy is at.
    pub current: PathBuf,
    /// The old copy, in the staging folder.
    pub backup: PathBuf,
    /// Where a rolled-back copy goes, in the staging folder.
    pub failed: PathBuf,
    /// The marker file.
    pub marker: PathBuf,
    /// How long to wait for the marker to go.
    pub deadline: Duration,
    /// The command that restarts the daemon from the restored copy, program
    /// first: `launchctl kickstart …` or `systemctl --user restart …`. Empty
    /// runs nothing.
    pub restart: Vec<String>,
}

/// What a watchdog run ended in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The marker went within the deadline. The backup is deleted.
    Confirmed,
    /// The marker was still there at the deadline, or the new copy was
    /// missing, so the old copy was put back.
    RolledBack {
        /// Whether the restart command ran and succeeded.
        restarted: bool,
    },
}

/// What a watchdog fails with.
#[derive(Debug, thiserror::Error)]
pub enum WatchdogError {
    /// The arguments aren't the ones [`WatchdogArgs::to_args`] writes.
    #[error("bad watchdog arguments: {0}")]
    Args(String),
    /// The old copy couldn't be put back.
    #[error(transparent)]
    Rollback(#[from] swap::SwapError),
}

impl WatchdogArgs {
    /// The arguments to give the watchdog, to follow the hidden subcommand's
    /// name.
    #[must_use]
    pub fn to_args(&self) -> Vec<String> {
        let path = |path: &Path| path.to_string_lossy().into_owned();
        let mut args = vec![
            "--current".to_owned(),
            path(&self.current),
            "--backup".to_owned(),
            path(&self.backup),
            "--failed".to_owned(),
            path(&self.failed),
            "--marker".to_owned(),
            path(&self.marker),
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
        let (mut current, mut backup, mut failed, mut marker) = (None, None, None, None);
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
                "--current" => current = Some(PathBuf::from(value)),
                "--backup" => backup = Some(PathBuf::from(value)),
                "--failed" => failed = Some(PathBuf::from(value)),
                "--marker" => marker = Some(PathBuf::from(value)),
                "--deadline-secs" => {
                    let seconds = value.parse().map_err(|_| {
                        WatchdogError::Args(format!("`{value}` is not a number of seconds"))
                    })?;
                    deadline = Duration::from_secs(seconds);
                }
                other => return Err(WatchdogError::Args(format!("unknown option {other}"))),
            }
        }
        let need = |value: Option<PathBuf>, name: &str| {
            value.ok_or_else(|| WatchdogError::Args(format!("{name} is missing")))
        };
        Ok(Self {
            current: need(current, "--current")?,
            backup: need(backup, "--backup")?,
            failed: need(failed, "--failed")?,
            marker: need(marker, "--marker")?,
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

/// Waits for the marker to go. Once it has, deletes the backup. If it is
/// still there at the deadline, or the new copy is missing, swaps the backup
/// back, clears the marker and runs the restart command.
///
/// A marker that is gone before the watchdog starts counts as cleared: the
/// new daemon was quicker.
///
/// # Errors
///
/// [`WatchdogError::Rollback`] when the old copy can't be put back.
pub fn watch(args: &WatchdogArgs) -> Result<Outcome, WatchdogError> {
    let started = Instant::now();
    let new_copy_missing = args.current.symlink_metadata().is_err();
    while !new_copy_missing && marker::is_armed(&args.marker) {
        if started.elapsed() >= args.deadline {
            return roll_back(args);
        }
        thread::sleep(POLL);
    }
    if new_copy_missing {
        return roll_back(args);
    }
    if let Err(error) = swap::remove_any(&args.backup) {
        tracing::warn!(%error, "couldn't delete the backup after a good update");
    }
    Ok(Outcome::Confirmed)
}

/// Puts the backup back at the install path, clears the marker and restarts
/// the daemon.
fn roll_back(args: &WatchdogArgs) -> Result<Outcome, WatchdogError> {
    swap::replace(&args.current, &args.backup, &args.failed)?;
    if let Err(error) = marker::confirm(&args.marker) {
        tracing::warn!(%error, "couldn't clear the marker after a rollback");
    }
    Ok(Outcome::RolledBack {
        restarted: restart(&args.restart),
    })
}

/// Runs the restart command; false when there is none, it can't run or it
/// fails.
fn restart(command: &[String]) -> bool {
    let Some((program, arguments)) = command.split_first() else {
        return false;
    };
    match Command::new(program).args(arguments).status() {
        Ok(status) => status.success(),
        Err(error) => {
            tracing::warn!(%error, "couldn't run the restart command");
            false
        }
    }
}

/// Starts the watchdog as a process of its own, so that it outlives the
/// daemon that starts it: `program` is the backup's binary, `leading` the
/// arguments that reach the hidden subcommand, and `args` what follows it.
///
/// On Linux the process starts in a transient systemd user unit when
/// `systemd-run` is there, so that restarting the daemon's own unit doesn't
/// kill it with the rest of the unit's cgroup. Anywhere else, and when
/// `systemd-run` fails, it starts in a process group of its own.
///
/// # Errors
///
/// The error of starting `program` directly, when nothing else worked.
pub fn spawn<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    if spawn_transient_unit(program, leading, args) {
        return Ok(());
    }
    spawn_direct(program, leading, args)
}

/// Starts the watchdog in its own process group, with no input or output.
fn spawn_direct<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
) -> std::io::Result<()> {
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

/// Starts the watchdog under `systemd-run --user`; whether that worked.
#[cfg(target_os = "linux")]
fn spawn_transient_unit<S: AsRef<OsStr>>(
    program: &Path,
    leading: &[S],
    args: &WatchdogArgs,
) -> bool {
    Command::new("systemd-run")
        .args(["--user", "--collect", "--quiet"])
        .arg(format!(
            "--unit=ensemblr-update-watchdog-{}",
            std::process::id()
        ))
        .arg("--")
        .arg(program)
        .args(leading)
        .args(args.to_args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A folder holding a new copy at `current` (saying `new`), a backup
    /// (saying `old`) and an armed marker, with a short deadline.
    fn setup(deadline: Duration) -> (tempfile::TempDir, WatchdogArgs) {
        let folder = tempfile::tempdir().expect("scratch folder");
        let args = WatchdogArgs {
            current: folder.path().join("current"),
            backup: folder.path().join("backup"),
            failed: folder.path().join("failed"),
            marker: folder.path().join("pending"),
            deadline,
            restart: Vec::new(),
        };
        fs::write(&args.current, "new").expect("current");
        fs::write(&args.backup, "old").expect("backup");
        marker::arm(&args.marker, "0.3.1").expect("armed");
        (folder, args)
    }

    /// Reads the file at `path`.
    fn text(path: &Path) -> String {
        fs::read_to_string(path).expect("readable")
    }

    #[test]
    fn arguments_survive_the_trip_through_the_command_line() {
        let (_folder, args) = setup(Duration::from_secs(42));
        let kickstart = ["launchctl", "kickstart", "-k", "gui/501/x y"].map(String::from);
        for restart in [Vec::new(), kickstart.to_vec()] {
            let args = WatchdogArgs {
                restart,
                ..args.clone()
            };
            assert_eq!(WatchdogArgs::parse(args.to_args()).expect("parsed"), args);
        }
    }

    #[test]
    fn bad_arguments_are_typed_errors() {
        for args in [
            vec![],
            vec!["--current".to_owned()],
            vec!["--bogus".to_owned(), "x".to_owned()],
            vec!["--deadline-secs".to_owned(), "soon".to_owned()],
        ] {
            assert!(matches!(
                WatchdogArgs::parse(args),
                Err(WatchdogError::Args(_))
            ));
        }
    }

    #[test]
    fn a_marker_cleared_in_time_confirms_the_update_and_deletes_the_backup() {
        let (_folder, args) = setup(Duration::from_secs(30));
        let marker = args.marker.clone();
        let clearing = thread::spawn(move || {
            thread::sleep(Duration::from_millis(400));
            marker::confirm(&marker).expect("cleared");
        });
        assert_eq!(watch(&args).expect("watched"), Outcome::Confirmed);
        clearing.join().expect("thread");
        assert_eq!(text(&args.current), "new");
        assert!(!args.backup.exists());
    }

    #[test]
    fn a_marker_gone_before_the_watchdog_starts_counts_as_cleared() {
        let (_folder, args) = setup(Duration::from_secs(30));
        marker::confirm(&args.marker).expect("cleared");
        assert_eq!(watch(&args).expect("watched"), Outcome::Confirmed);
    }

    #[test]
    fn a_marker_still_armed_at_the_deadline_rolls_back_and_restarts() {
        let (folder, mut args) = setup(Duration::from_millis(300));
        let witness = folder.path().join("restarted");
        args.restart = vec!["touch".to_owned(), witness.to_string_lossy().into_owned()];
        let outcome = watch(&args).expect("watched");
        assert_eq!(outcome, Outcome::RolledBack { restarted: true });
        assert_eq!(text(&args.current), "old");
        assert_eq!(text(&args.failed), "new");
        assert!(!marker::is_armed(&args.marker));
        assert!(witness.exists());
    }

    #[test]
    fn a_failing_restart_command_is_reported_but_the_rollback_stands() {
        let (_folder, mut args) = setup(Duration::ZERO);
        args.restart = vec!["/nonexistent/restart".to_owned()];
        let outcome = watch(&args).expect("watched");
        assert_eq!(
            (outcome, text(&args.current).as_str()),
            (Outcome::RolledBack { restarted: false }, "old")
        );
    }

    #[test]
    fn a_missing_new_copy_rolls_back_at_once() {
        let (_folder, args) = setup(Duration::from_secs(30));
        fs::remove_file(&args.current).expect("lost");
        let started = Instant::now();
        assert_eq!(
            watch(&args).expect("watched"),
            Outcome::RolledBack { restarted: false }
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(text(&args.current), "old");
    }

    #[test]
    fn run_takes_the_hidden_subcommands_arguments() {
        let (_folder, args) = setup(Duration::from_millis(100));
        assert_eq!(
            run(args.to_args()).expect("ran"),
            Outcome::RolledBack { restarted: false }
        );
    }
}
