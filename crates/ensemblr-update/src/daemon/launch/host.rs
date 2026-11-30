//! What the launcher asks of the machine it runs on: commands, environment,
//! the instance lock's holders and signals. Tests substitute a recording fake,
//! so nothing here ever reaches a real service manager.

use std::ffi::{OsStr, OsString};
use std::fs::{File, TryLockError};
use std::io::{self, Read as _, Seek as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal};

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

    /// The processes that hold `lock` exclusively, sorted.
    ///
    /// # Errors
    ///
    /// The process table couldn't be read.
    fn lock_holders(&self, lock: &Path) -> io::Result<Vec<u32>>;

    /// The `pid version` line the daemon holding `lock` wrote into it, or
    /// nothing when the file is absent, unreadable or not in that shape.
    fn lock_identity(&self, lock: &Path) -> Option<LockIdentity>;

    /// Validates the process behind `pid`, then sends SIGTERM or SIGKILL.
    /// Returns false when validation fails or the process is already gone.
    fn terminate(
        &self,
        pid: u32,
        force: bool,
        candidate: &dyn Fn(&Process) -> io::Result<bool>,
    ) -> io::Result<bool>;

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

/// Kernel process identity, including birth time and the actual executable.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Process {
    pub(super) uid: u32,
    pub(super) exe: PathBuf,
    pub(super) start: (u64, u64),
}

/// The real machine.
#[derive(Debug, Clone, Copy)]
pub(super) struct System;

impl Host for System {
    fn run(&self, program: &str, args: &[OsString]) -> io::Result<String> {
        let (status, output, _) = bounded(program, args)?;
        if !status.success() {
            return Err(io::Error::other(format!("{program} exited with {status}")));
        }
        Ok(output)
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
        if !locked(lock)? {
            return Ok(Vec::new());
        }
        #[cfg(target_os = "linux")]
        let holders = proc_holders(lock)?;
        #[cfg(target_os = "macos")]
        let holders = lsof_holders(lock)?;
        if holders.is_empty() && locked(lock)? {
            return Err(io::Error::other(
                "instance lock is held but its owner cannot be determined",
            ));
        }
        Ok(holders)
    }

    fn lock_identity(&self, lock: &Path) -> Option<LockIdentity> {
        parse_lock_identity(&std::fs::read_to_string(lock).ok()?)
    }

    /// On macOS a PID can still be reused between the final kernel check and
    /// the signal. Linux pins the process with a pidfd before validating it.
    fn terminate(
        &self,
        pid: u32,
        force: bool,
        candidate: &dyn Fn(&Process) -> io::Result<bool>,
    ) -> io::Result<bool> {
        let pid = i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .ok_or_else(|| io::Error::other("invalid process id"))?;
        #[cfg(target_os = "linux")]
        let fd = match rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::SRCH) => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        let Some(first) = process(pid) else {
            return Ok(false);
        };
        if !candidate(&first)? || process(pid).as_ref() != Some(&first) {
            return Ok(false);
        }
        let signal = if force { Signal::KILL } else { Signal::TERM };
        #[cfg(target_os = "linux")]
        let result = rustix::process::pidfd_send_signal(&fd, signal);
        #[cfg(target_os = "macos")]
        let result = rustix::process::kill_process(pid, signal);
        match result {
            Err(rustix::io::Errno::SRCH) => Ok(false),
            other => other.map(|()| true).map_err(io::Error::from),
        }
    }

    fn serving(&self, socket: &Path) -> bool {
        UnixStream::connect(socket).is_ok()
    }

    fn pause(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// Runs a helper with the same deadline and bounded output for stdout and stderr.
fn bounded(program: &str, args: &[OsString]) -> io::Result<(ExitStatus, String, String)> {
    let output = tempfile::tempfile()?;
    let errors = tempfile::tempfile()?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(errors.try_clone()?)
        .spawn()?;
    let status = command_exit(&mut child, program)?;
    Ok((status, read_output(output)?, read_output(errors)?))
}

/// Reads at most the portion of the command's output needed by the launcher.
fn read_output(mut output: File) -> io::Result<String> {
    output.rewind()?;
    let mut text = Vec::new();
    output.take(COMMAND_OUTPUT_LIMIT).read_to_end(&mut text)?;
    Ok(String::from_utf8_lossy(&text).into_owned())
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

/// Probes the flock without retaining it; an open file alone is not a lock.
fn locked(lock: &Path) -> io::Result<bool> {
    let file = match File::options()
        .read(true)
        .write(true)
        .custom_flags(
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                .bits()
                .cast_signed(),
        )
        .open(lock)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match file.try_lock() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Reads Linux's granted whole-file exclusive locks by device and inode.
#[cfg(target_os = "linux")]
fn proc_holders(lock: &Path) -> io::Result<Vec<u32>> {
    use std::os::unix::fs::MetadataExt as _;
    let metadata = std::fs::metadata(lock)?;
    let major = rustix::fs::major(metadata.dev());
    let minor = rustix::fs::minor(metadata.dev());
    Ok(parse_proc_locks(
        &std::fs::read_to_string("/proc/locks")?,
        (major, minor, metadata.ino()),
    ))
}

/// Extracts granted Linux flock holders of the file identified by major, minor and inode.
#[cfg(any(test, target_os = "linux"))]
pub(super) fn parse_proc_locks(text: &str, file: (u32, u32, u64)) -> Vec<u32> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            fields.next()?;
            if fields.next()? != "FLOCK"
                || fields.next()? != "ADVISORY"
                || fields.next()? != "WRITE"
            {
                return None;
            }
            let pid = fields.next()?.parse().ok()?;
            let mut parts = fields.next()?.split(':');
            let major = u32::from_str_radix(parts.next()?, 16).ok()?;
            let minor = u32::from_str_radix(parts.next()?, 16).ok()?;
            let inode = parts.next()?.parse().ok()?;
            ((major, minor, inode) == file).then_some(pid)
        })
        .collect()
}

/// Runs macOS lsof without blocking kernel probes. A normal no-match
/// exit is 1 with no diagnostic or output. Every other failure forbids a signal.
#[cfg(target_os = "macos")]
fn lsof_holders(lock: &Path) -> io::Result<Vec<u32>> {
    let mut args = words(&["-b", "-nP", "-Fpl", "--"]);
    args.push(lock.canonicalize()?.into_os_string());
    let (status, output, errors) = bounded("/usr/sbin/lsof", &args)?;
    if status.success() {
        Ok(parse_lsof(&output))
    } else if status.code() == Some(1) && output.is_empty() && errors.is_empty() {
        Ok(Vec::new())
    } else {
        Err(io::Error::other(format!(
            "lsof exited with {status}: {errors}"
        )))
    }
}

/// Reads lsof's PID and whole-file exclusive write-lock fields.
#[cfg(any(test, target_os = "macos"))]
pub(super) fn parse_lsof(text: &str) -> Vec<u32> {
    let mut pid = None;
    let mut holders = Vec::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix('p') {
            pid = value.parse().ok();
        } else if line == "lW"
            && let Some(pid) = pid
        {
            holders.push(pid);
        }
    }
    holders.sort_unstable();
    holders.dedup();
    holders
}

/// Queries the executable, effective UID and process start ticks from procfs.
#[cfg(target_os = "linux")]
fn process(pid: Pid) -> Option<Process> {
    let root = PathBuf::from(format!("/proc/{}", pid.as_raw_nonzero()));
    let status = std::fs::read_to_string(root.join("status")).ok()?;
    let uid = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    let stat = std::fs::read_to_string(root.join("stat")).ok()?;
    let start = stat
        .rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()?;
    let exe = std::fs::read_link(root.join("exe")).ok()?;
    Some(Process {
        uid,
        exe,
        start: (start, 0),
    })
}

/// The kernel's path to the current executable, including moves after launch.
#[cfg(target_os = "macos")]
pub(super) fn running_executable() -> Option<PathBuf> {
    process(rustix::process::getpid()).map(|process| process.exe)
}

/// Queries the executable, effective UID and microsecond process birth time from libproc.
#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "libproc exposes macOS process birth times and executable paths"
)]
fn process(pid: Pid) -> Option<Process> {
    use std::os::unix::ffi::OsStringExt as _;
    let pid = pid.as_raw_nonzero().get();
    let mut detail = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let length = i32::try_from(std::mem::size_of::<libc::proc_bsdinfo>()).ok()?;
    let mut executable = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: Both buffers have the sizes reported to libproc; the struct is read only on a full write.
    let (detail, used) = unsafe {
        if libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            detail.as_mut_ptr().cast(),
            length,
        ) != length
        {
            return None;
        }
        let used = libc::proc_pidpath(
            pid,
            executable.as_mut_ptr().cast(),
            u32::try_from(executable.len()).ok()?,
        );
        (detail.assume_init(), usize::try_from(used).ok()?)
    };
    let bytes = executable.get(..used)?;
    let bytes = bytes.strip_suffix(&[0]).unwrap_or(bytes);
    if bytes.is_empty() {
        return None;
    }
    Some(Process {
        uid: detail.pbi_uid,
        exe: PathBuf::from(OsString::from_vec(bytes.to_vec())),
        start: (detail.pbi_start_tvsec, detail.pbi_start_tvusec),
    })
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

/// `OsStr` form of a UTF-8 string, for command arguments built from parts.
pub(super) fn joined(prefix: &str, value: &OsStr) -> OsString {
    let mut argument = OsString::from(prefix);
    argument.push(value);
    argument
}
