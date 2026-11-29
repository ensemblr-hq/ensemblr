//! What the launcher asks of the machine it runs on: commands, environment,
//! the instance lock's holders and signals. Tests substitute a recording fake,
//! so nothing here ever reaches a real service manager.

use std::ffi::{OsStr, OsString};
use std::io::{self, Read as _, Seek as _};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process};

/// How long a service-manager command may hold the watchdog or relaunch.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(8);
/// The most output needed to inspect a service-manager response.
const COMMAND_OUTPUT_LIMIT: u64 = 128 * 1024;

/// The machine the launcher runs on.
pub(super) trait Host {
    /// Runs `program` to completion and returns what it printed.
    ///
    /// # Errors
    ///
    /// The program couldn't start or exited with a failure status.
    fn run(&self, program: &str, args: &[OsString]) -> io::Result<String>;

    /// The environment variable `name` of this process.
    fn var(&self, name: &str) -> Option<OsString>;

    /// This process's id.
    fn pid(&self) -> u32;

    /// The user this process runs as.
    fn uid(&self) -> u32;

    /// The processes that hold `lock` open, sorted.
    ///
    /// # Errors
    ///
    /// The process table couldn't be read.
    fn lock_holders(&self, lock: &Path) -> io::Result<Vec<u32>>;

    /// The `pid version` line the daemon holding `lock` wrote into it, or
    /// nothing when the file is absent, unreadable or not in that shape.
    fn lock_identity(&self, lock: &Path) -> Option<LockIdentity>;

    /// Sends SIGTERM, or SIGKILL when `force`, to `pid`. A process that is
    /// already gone is not an error.
    ///
    /// # Errors
    ///
    /// The signal couldn't be sent.
    fn terminate(&self, pid: u32, force: bool) -> io::Result<()>;

    /// Whether a daemon accepts connections on `socket`.
    fn serving(&self, socket: &Path) -> bool;

    /// Waits for `duration` between two polls.
    fn pause(&self, duration: Duration);
}

/// Who the instance lock's file says holds it: the daemon writes its process
/// id and version while it holds the lock exclusively.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LockIdentity {
    pub(super) pid: u32,
    pub(super) version: String,
}

/// The real machine.
#[derive(Debug, Clone, Copy)]
pub(super) struct System;

impl Host for System {
    fn run(&self, program: &str, args: &[OsString]) -> io::Result<String> {
        let mut output = tempfile::tempfile()?;
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(Stdio::null())
            .spawn()?;
        let status = command_exit(&mut child, program)?;
        if !status.success() {
            return Err(io::Error::other(format!("{program} exited with {status}")));
        }
        output.rewind()?;
        let mut text = Vec::new();
        output.take(COMMAND_OUTPUT_LIMIT).read_to_end(&mut text)?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    }

    fn var(&self, name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }

    fn pid(&self) -> u32 {
        std::process::id()
    }

    fn uid(&self) -> u32 {
        rustix::process::getuid().as_raw()
    }

    fn lock_holders(&self, lock: &Path) -> io::Result<Vec<u32>> {
        if cfg!(target_os = "linux") {
            proc_holders(Path::new("/proc"), lock)
        } else {
            lsof_holders(lock)
        }
    }

    fn lock_identity(&self, lock: &Path) -> Option<LockIdentity> {
        parse_lock_identity(&std::fs::read_to_string(lock).ok()?)
    }

    fn terminate(&self, pid: u32, force: bool) -> io::Result<()> {
        let pid = i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .ok_or_else(|| io::Error::other("invalid process id"))?;
        let signal = if force { Signal::KILL } else { Signal::TERM };
        match kill_process(pid, signal) {
            Err(rustix::io::Errno::SRCH) => Ok(()),
            other => other.map_err(io::Error::from),
        }
    }

    fn serving(&self, socket: &Path) -> bool {
        UnixStream::connect(socket).is_ok()
    }

    fn pause(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// Waits for the command running `program`, killing it if the service manager stalls.
fn command_exit(child: &mut Child, program: &str) -> io::Result<ExitStatus> {
    let deadline = Instant::now() + COMMAND_TIMEOUT;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            let _killed = child.kill();
            let _reaped = child.try_wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("{program} did not finish"),
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Turns string words into command arguments.
pub(super) fn words(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

/// The processes under `root` (a `/proc`) with a descriptor on `lock`. A
/// missing lock file has no holder; a process that vanishes or hides its
/// descriptors is skipped.
///
/// # Errors
///
/// `root` or the lock file couldn't be read.
pub(super) fn proc_holders(root: &Path, lock: &Path) -> io::Result<Vec<u32>> {
    let lock = match std::fs::canonicalize(lock) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut holders = Vec::new();
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(descriptors) = std::fs::read_dir(entry.path().join("fd")) else {
            continue;
        };
        let open = descriptors
            .flatten()
            .any(|descriptor| std::fs::read_link(descriptor.path()).is_ok_and(|to| to == lock));
        if open {
            holders.push(pid);
        }
    }
    holders.sort_unstable();
    Ok(holders)
}

/// The processes `lsof` lists for `lock`; none when it lists nothing.
///
/// # Errors
///
/// `lsof` couldn't start.
fn lsof_holders(lock: &Path) -> io::Result<Vec<u32>> {
    let output = Command::new("/usr/sbin/lsof")
        .args(["-t", "--"])
        .arg(lock)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    Ok(parse_pids(&String::from_utf8_lossy(&output.stdout)))
}

/// Reads a lock file's `pid version` line.
pub(super) fn parse_lock_identity(text: &str) -> Option<LockIdentity> {
    let mut fields = text.lines().next()?.split_whitespace();
    let pid = fields.next()?.parse().ok()?;
    let version = fields.next()?.to_owned();
    fields
        .next()
        .is_none()
        .then_some(LockIdentity { pid, version })
}

/// Reads the process ids `lsof -t` prints, one per line.
pub(super) fn parse_pids(text: &str) -> Vec<u32> {
    let mut pids: Vec<u32> = text
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect();
    pids.sort_unstable();
    pids.dedup();
    pids
}

/// `OsStr` form of a UTF-8 string, for command arguments built from parts.
pub(super) fn joined(prefix: &str, value: &OsStr) -> OsString {
    let mut argument = OsString::from(prefix);
    argument.push(value);
    argument
}
