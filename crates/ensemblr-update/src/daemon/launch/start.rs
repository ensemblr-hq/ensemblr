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

/// The AppImage launch mode the packaged unit sets where FUSE is missing.
const EXTRACT_AND_RUN: &str = "APPIMAGE_EXTRACT_AND_RUN";

/// Keeps the extracted AppImage; packaging sets it with [`EXTRACT_AND_RUN`].
const NO_CLEANUP: &str = "NO_CLEANUP";

/// The display variables a reopened window needs, passed on by value.
const DISPLAY_VARS: [&str; 3] = ["DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY"];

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
            Self::Systemd { unit } => host
                .run(
                    "systemctl",
                    &words(&["--user", "show", "--property=MainPID", "--value", unit]),
                )
                .is_ok_and(|pid| pid.trim() == "0"),
            Self::Launchd { target } => host
                .run("/bin/launchctl", &words(&["print", target]))
                .is_ok_and(|job| {
                    job.lines().any(|line| line.trim() == "state = not running")
                        && !job.lines().any(|line| line.trim().starts_with("pid = "))
                }),
        }
    }

    /// Whether systemd has accepted a restart job for the caller’s unit.
    /// The old main process must exit before the synchronous restart can finish.
    pub(super) fn stopping_caller(&self, host: &dyn Host) -> bool {
        let Self::Systemd { unit } = self else {
            return false;
        };
        let args = words(&["--user", "list-jobs", "--no-legend", "--no-pager", unit]);
        host.run("systemctl", &args).is_ok_and(|jobs| {
            jobs.lines().any(|line| {
                let mut fields = line.split_whitespace();
                fields.nth(1) == Some(unit.as_str()) && fields.next() == Some("restart")
            })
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
            Self::Unit(unit) => host
                .run("systemctl", &words(&["--user", "is-active", unit]))
                .is_err(),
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

/// The AppImage launch mode this process runs under, for the daemon and the
/// watchdog: the extraction flag, and the keep-extracted flag only with it.
pub(super) fn appimage_mode(host: &dyn Host) -> Vec<(OsString, OsString)> {
    let Some(extract) = host.var(EXTRACT_AND_RUN) else {
        return Vec::new();
    };
    let mut mode = vec![(OsString::from(EXTRACT_AND_RUN), extract)];
    if let Some(keep) = host.var(NO_CLEANUP) {
        mode.push((OsString::from(NO_CLEANUP), keep));
    }
    mode
}

/// The display variables this process has, so a window opened outside its
/// unit still reaches the screen.
fn display_env(host: &dyn Host) -> Vec<(OsString, OsString)> {
    DISPLAY_VARS
        .iter()
        .filter_map(|&name| Some((OsString::from(name), host.var(name)?)))
        .collect()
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
pub(super) fn open_in_unit(host: &dyn Host, unit: &str, program: &OsString) -> io::Result<bool> {
    if !under_systemd(host) {
        return Ok(false);
    }
    let mut env = appimage_mode(host);
    env.extend(display_env(host));
    transient(host, unit, program, &[], &env).map(|()| true)
}

/// Starts the standalone daemon `program args` for the watchdog or a relaunch.
/// Passes the app’s `socket` override when supplied.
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
    socket: Option<(App, &Path)>,
) -> io::Result<Started> {
    let mut env = appimage_mode(host);
    env.push(("ENSEMBLR_UPDATE_SUPERVISED".into(), "1".into()));
    if let Some((app, path)) = socket {
        let name = match app {
            App::Ensemblr => "ENSEMBLR_SOCKET",
            App::Concierge => "CONCIERGE_SOCKET",
        };
        env.push((name.into(), path.as_os_str().to_owned()));
    }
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
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    command
}
