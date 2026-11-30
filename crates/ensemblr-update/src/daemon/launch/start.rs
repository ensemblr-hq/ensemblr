//! Starting the daemon: through its service manager, in a transient systemd
//! unit of its own, or as a child process, and stopping what was started.

use std::ffi::OsString;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use crate::App;

use super::holder::{POLL, lock_path};
use super::host::{Host, joined, words};

/// Polls of a stopping standalone child before SIGKILL: four seconds.
const STOP_POLLS: u32 = 40;

/// The service manager's own job for the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Service {
    /// The packaged systemd user unit.
    Systemd { unit: String },
    /// The launchd GUI agent, as `gui/<uid>/<label>`.
    Launchd { target: String },
}

impl Service {
    /// The service this platform's package registers for `app`.
    pub(super) fn of(app: App) -> Self {
        if cfg!(target_os = "macos") {
            let label = match app {
                App::Ensemblr => "dev.ensemblr.app.daemon",
                App::Concierge => "dev.ensemblr.concierge.daemon",
            };
            let uid = rustix::process::getuid().as_raw();
            Self::Launchd {
                target: format!("gui/{uid}/{label}"),
            }
        } else {
            Self::Systemd {
                unit: format!("{}-daemon.service", app.as_str()),
            }
        }
    }

    /// Restarts the service. The old daemon asks without waiting, because the
    /// restart ends it. The watchdog is `patient`: it clears a start-rate
    /// failure first, then waits for the result.
    ///
    /// # Errors
    ///
    /// The service manager refused the restart.
    pub(super) fn restart(&self, host: &dyn Host, patient: bool) -> io::Result<()> {
        match self {
            Self::Systemd { unit } if patient => {
                if let Err(error) = host.run("systemctl", &words(&["--user", "reset-failed", unit]))
                {
                    tracing::warn!(%error, "couldn't clear the daemon unit's failed state");
                }
                host.run("systemctl", &words(&["--user", "restart", unit]))
                    .map(drop)
            }
            Self::Systemd { unit } => host
                .run(
                    "systemctl",
                    &words(&["--user", "--no-block", "restart", unit]),
                )
                .map(drop),
            Self::Launchd { target } => host
                .run("/bin/launchctl", &words(&["kickstart", "-k", target]))
                .map(drop),
        }
    }

    /// Whether the service manager knows the daemon has exited. An unavailable
    /// status leaves a potentially live daemon alone until the watchdog deadline.
    fn exited(&self, host: &dyn Host) -> bool {
        match self {
            Self::Systemd { unit } => {
                !Self::job_pending(host, unit) && systemd_inactive(host, unit)
            }
            Self::Launchd { target } => host
                .run("/bin/launchctl", &words(&["print", target]))
                .is_ok_and(|job| {
                    job.lines().any(|line| line.trim() == "state = not running")
                        && !job.lines().any(|line| line.trim().starts_with("pid = "))
                }),
        }
    }

    /// Polls an uncertain restart briefly. The manager retains ownership even
    /// if it gives no conclusive result, so the caller never spawns a duplicate.
    pub(super) fn observe_restart(&self, host: &dyn Host, socket: Option<&Path>) {
        for _ in 0..3 {
            if socket.is_some_and(|socket| {
                host.lock_holders(&lock_path(socket))
                    .is_ok_and(|holders| !holders.is_empty())
            }) || self.exited(host)
            {
                break;
            }
            host.pause(POLL);
        }
    }

    /// Checks for any queued systemd job. An unreadable listing may still hide a job.
    fn job_pending(host: &dyn Host, unit: &str) -> bool {
        host.run(
            "systemctl",
            &words(&["--user", "list-jobs", "--no-legend", "--no-pager", unit]),
        )
        .map_or(true, |jobs| {
            jobs.lines()
                .any(|line| line.split_whitespace().nth(1) == Some(unit))
        })
    }

    /// Whether this process is the one the service runs: under systemd it sits
    /// in the app's own unit, under launchd the job runs this process from this
    /// bundle's daemon.
    pub(super) fn runs_this_process(&self, host: &dyn Host, daemon: &Path) -> bool {
        match self {
            Self::Systemd { unit } => std::fs::read_to_string("/proc/self/cgroup")
                .is_ok_and(|text| unit_in_cgroup(&text, unit)),
            Self::Launchd { target } => host
                .run("/bin/launchctl", &words(&["print", target]))
                .is_ok_and(|printed| job_runs(&printed, host.pid(), daemon)),
        }
    }
}

/// Whether a `/proc/<pid>/cgroup` listing places the process in `unit`.
pub(super) fn unit_in_cgroup(text: &str, unit: &str) -> bool {
    text.lines()
        .any(|line| line.rsplit('/').next() == Some(unit))
}

/// Whether `launchctl print` shows a job running as `pid` from `daemon`.
/// Launchd prints resolved paths, and an `SMAppService` job quotes its program.
pub(super) fn job_runs(printed: &str, pid: u32, daemon: &Path) -> bool {
    let daemon = std::fs::canonicalize(daemon).unwrap_or_else(|_| daemon.to_owned());
    let daemon = daemon.to_string_lossy();
    let running = format!("pid = {pid}");
    let program = format!("program = {daemon}");
    let quoted = format!("\"{daemon}\"");
    printed.lines().any(|line| line.trim() == running)
        && (printed.contains(&quoted) || printed.lines().any(|line| line.trim() == program))
}

/// A daemon started by the launcher, and the handle that stops it.
#[derive(Debug)]
pub(super) enum Started {
    /// The service manager started it; the lock holder is its handle.
    Managed(Service),
    /// A standalone child in a process group of its own.
    Child(Child),
    /// A transient systemd user unit, so it survives the watchdog's own unit.
    Unit(String),
}

impl Started {
    /// Stops the daemon this started, for a rollback.
    ///
    /// # Errors
    ///
    /// The child or the unit could not be stopped.
    pub(super) fn stop(&mut self, host: &dyn Host) -> io::Result<()> {
        match self {
            Self::Managed(_) => Ok(()),
            Self::Child(child) => stop_child(host, child),
            Self::Unit(unit) => host
                .run("systemctl", &words(&["--user", "stop", unit]))
                .map(drop),
        }
    }

    /// Whether the daemon this started is no longer there: a child that
    /// exited, a unit that isn't active, or a managed daemon with no instance
    /// lock holder.
    pub(super) fn gone(&mut self, host: &dyn Host, socket: Option<&Path>) -> bool {
        match self {
            Self::Child(child) => child.try_wait().is_ok_and(|status| status.is_some()),
            Self::Unit(unit) => systemd_inactive(host, unit),
            Self::Managed(service) => {
                service.exited(host)
                    && socket.is_some_and(|socket| {
                        host.lock_holders(&lock_path(socket))
                            .is_ok_and(|holders| holders.is_empty())
                    })
            }
        }
    }
}

/// Whether systemd confirms the unit has stopped. A timeout gives no such proof.
fn systemd_inactive(host: &dyn Host, unit: &str) -> bool {
    host.run(
        "systemctl",
        &words(&["--user", "show", "--property=ActiveState", "--value", unit]),
    )
    .is_ok_and(|state| matches!(state.trim(), "inactive" | "failed"))
}

/// Gives the exact standalone child a chance to release its socket, then reaps
/// its process group.
fn stop_child(host: &dyn Host, child: &mut Child) -> io::Result<()> {
    let group = i32::try_from(child.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .ok_or_else(|| io::Error::other("invalid standalone process group"))?;
    let _stopping = rustix::process::kill_process_group(group, rustix::process::Signal::TERM);
    for _ in 0..STOP_POLLS {
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        host.pause(POLL);
    }
    let _killed = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    child.wait().map(drop)
}

/// Whether this process runs as a systemd unit, which sets `INVOCATION_ID`.
pub(super) fn under_systemd(host: &dyn Host) -> bool {
    host.var("INVOCATION_ID").is_some()
}

/// Starts `program` in a transient systemd user unit named `unit`, whose
/// processes belong to no other unit. The unit's type is `exec`, so success
/// means the program really started.
///
/// # Errors
///
/// `systemd-run` refused or failed.
pub(super) fn transient(
    host: &dyn Host,
    unit: &str,
    program: &OsString,
    args: &[OsString],
    env: &[(OsString, OsString)],
) -> io::Result<()> {
    let mut command = words(&["--user", "--collect", "--quiet", "--property=Type=exec"]);
    command.push(format!("--unit={unit}").into());
    for (name, value) in env {
        let mut setting = joined("--setenv=", name);
        setting.push("=");
        setting.push(value);
        command.push(setting);
    }
    command.push("--".into());
    command.push(program.clone());
    command.extend(args.iter().cloned());
    host.run("systemd-run", &command).map(drop)
}

/// Opens the installed app in a transient unit of its own when this process
/// runs under systemd, because a child of the daemon's unit dies with it.
///
/// # Errors
///
/// `systemd-run` could not move the app into its own unit.
pub(super) fn open_in_unit(
    host: &dyn Host,
    unit: &str,
    program: &OsString,
    env: &[(OsString, OsString)],
) -> io::Result<bool> {
    if !under_systemd(host) {
        return Ok(false);
    }
    transient(host, unit, program, &[], env).map(|()| true)
}

/// Starts the standalone daemon `program args` for the watchdog or a relaunch.
/// Passes the resolved instance environment supplied by the launcher.
/// Under systemd it gets a transient unit named `unit`, and there is no
/// fallback to a child, which would die with the watchdog's own unit.
///
/// # Errors
///
/// The unit or the process couldn't start.
pub(super) fn start_daemon(
    host: &dyn Host,
    unit: &str,
    program: &OsString,
    args: &[OsString],
    env: &[(OsString, OsString)],
) -> io::Result<Started> {
    let mut env = env.to_vec();
    env.push(("ENSEMBLR_UPDATE_SUPERVISED".into(), "1".into()));
    if under_systemd(host) {
        transient(host, unit, program, args, &env)?;
        return Ok(Started::Unit(unit.to_owned()));
    }
    let mut command = isolated(program, args);
    command
        .env_remove("ENSEMBLR_SOCKET")
        .env_remove("CONCIERGE_SOCKET")
        .envs(env);
    command.spawn().map(Started::Child)
}

/// Creates an independent launch command without an inherited AppImage mount
/// path or a supervised marker.
pub(super) fn isolated(program: &OsString, args: &[OsString]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .env_remove("APPDIR")
        .env_remove("APPIMAGE")
        .env_remove("OWD")
        .env_remove("ENSEMBLR_UPDATE_SUPERVISED")
        .env_remove("ENSEMBLR_UPDATE_IMAGE_INODE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    command
}
