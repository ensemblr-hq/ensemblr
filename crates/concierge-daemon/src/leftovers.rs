//! The `claude` processes and Connector programs a dead daemon leaves
//! running, and the next daemon's sweep of them.
//!
//! Every `claude`, and every Connector's program the daemon runs on the host
//! (ADR 0056), runs in a process group of its own, so that stopping a Task
//! also stops what it started. When the daemon dies, nothing ties that
//! group to it everywhere: systemd kills the unit's whole cgroup and
//! bubblewrap's `--die-with-parent` covers a sandboxed `claude`, but
//! launchd kills only the job's own process group and Seatbelt has no
//! `--die-with-parent`. A Task's `claude` then finishes its turn with nobody
//! watching, in Auto mode keeps running tools, and a message sent meanwhile
//! starts a second `claude` on the same Claude Code session.
//!
//! So the [`Ledger`] keeps one record per running group in `process-groups`,
//! beside the sandbox sessions in the socket's directory: written when the
//! process starts, removed when it is reaped. At startup, once the socket
//! is held, so no other daemon's processes are among them, [`sweep`] stops
//! every group the records name and removes the records. It works the same
//! on both platforms.

mod boot;
mod start_time;

use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use concierge_harness::{GroupLedger, Registration};
use rustix::io::Errno;
use rustix::process::{
    Pid, Signal, getpgrp, kill_process_group, test_kill_process, test_kill_process_group,
};
use serde::{Deserialize, Serialize};

/// The directory of records, inside the socket's.
const DIRECTORY: &str = "process-groups";

/// How long a group gets to end after `SIGTERM`, all groups together.
const TERM_GRACE: Duration = Duration::from_secs(3);

/// How long a group gets to end after `SIGKILL`, all groups together. It
/// only waits for the kernel; one that outlasts it is stuck in the kernel.
const KILL_GRACE: Duration = Duration::from_secs(1);

/// How often a stopping group is looked at.
const POLL: Duration = Duration::from_millis(25);

/// How long each signal gets before the next one, for the tests to shorten.
#[derive(Debug, Clone, Copy)]
struct Graces {
    term: Duration,
    kill: Duration,
}

/// What the sweep asks the system, so the tests can make it fail.
#[derive(Clone, Copy)]
struct Probe {
    /// [`boot::id`].
    boot: fn() -> Option<String>,
    /// [`start_time::of`].
    start_time: fn(u32) -> Option<String>,
    /// Whether the system says, for certain, that no process has this pid.
    is_gone: fn(u32) -> bool,
}

impl Probe {
    const SYSTEM: Self = Self {
        boot: boot::id,
        start_time: start_time::of,
        is_gone: no_such_process,
    };
}

/// Whether `pid` is certainly nobody's: `kill(pid, 0)` says `ESRCH`. Any
/// other answer, an error included, is not certain.
fn no_such_process(pid: u32) -> bool {
    i32::try_from(pid)
        .ok()
        .and_then(Pid::from_raw)
        .is_some_and(|pid| test_kill_process(pid) == Err(Errno::SRCH))
}

/// What the ledger writes for one process: its process group, which is its
/// leader's pid, when that leader started and which boot of the machine
/// that was. A pid alone can belong to another process by the next daemon's
/// time, and so can a pid and a start time from another boot, which the
/// records outlive on macOS; the three can't.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    group: u32,
    started: String,
    boot: String,
}

impl Record {
    /// The record of `group` as it runs now, or `None` if its leader is
    /// gone or the system won't say when it started or which boot this is.
    fn of(group: u32) -> Option<Self> {
        Some(Self {
            group,
            started: start_time::of(group)?,
            boot: boot::id()?,
        })
    }

    /// Where it lives in `directory`.
    fn path(&self, directory: &Path) -> PathBuf {
        directory.join(format!("{}.json", self.group))
    }

    /// Whether the group's leader is still the process the record is of.
    /// A leader the system can't be read about is not gone: that takes the
    /// system saying so.
    fn standing(&self, probe: &Probe) -> Standing {
        match (probe.start_time)(self.group) {
            Some(started) if started == self.started => Standing::Same,
            Some(_) => Standing::Recycled,
            None if (probe.is_gone)(self.group) => Standing::Gone,
            None => Standing::Unreadable,
        }
    }

    /// The group, unless it is one that must never be signalled: the
    /// daemon's own, or one that is no process group the daemon started.
    fn target(&self) -> Option<Pid> {
        let pid = i32::try_from(self.group).ok().filter(|&pid| pid > 1)?;
        Pid::from_raw(pid).filter(|&group| group != getpgrp())
    }
}

/// What became of the process a record names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// Nothing runs under its pid.
    Gone,
    /// Something else runs under its pid.
    Recycled,
    /// The same process, by pid and start time.
    Same,
    /// Something runs under its pid that the system won't say anything
    /// about.
    Unreadable,
}

/// The daemon's ledger of running process groups, kept in files so the next
/// daemon can read it.
#[derive(Debug)]
pub(crate) struct Ledger {
    directory: PathBuf,
}

impl Ledger {
    /// A ledger in `socket_directory`, which the daemon has made private.
    pub(crate) fn new(socket_directory: &Path) -> Self {
        Self {
            directory: socket_directory.join(DIRECTORY),
        }
    }

    /// Writes the record of `group` and returns the entry that removes it.
    /// `None` when there is nothing to write: the leader is already gone, or
    /// the record can't be written, which is logged. A process that isn't
    /// on the ledger is a risk, not a reason to fail its Task.
    fn write(&self, group: u32) -> Option<Entry> {
        let Some(record) = Record::of(group) else {
            tracing::debug!(group, "a process group has no start time or boot to record");
            return None;
        };
        let path = record.path(&self.directory);
        match self.save(&record, &path) {
            Ok(()) => Some(Entry { path }),
            Err(error) => {
                tracing::warn!(%error, group, "couldn't record a process group; a crash would leave it running");
                None
            }
        }
    }

    /// Writes `record` to `path` in one step, so a crash leaves a whole
    /// record or none, and the directory private if it has to be made.
    fn save(&self, record: &Record, path: &Path) -> io::Result<()> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.directory)?;
        let partial = path.with_extension("json.partial");
        let mut file = File::create(&partial)?;
        serde_json::to_writer(&mut file, record)?;
        // On disk before it has its name, so a crash can't leave a name
        // with nothing behind it.
        file.sync_all()?;
        fs::rename(partial, path)
    }
}

impl GroupLedger for Ledger {
    fn started(&self, group: u32) -> Registration {
        Registration::new(self.write(group))
    }
}

/// One record on disk, which goes when the entry does.
#[derive(Debug)]
struct Entry {
    path: PathBuf,
}

impl Drop for Entry {
    fn drop(&mut self) {
        match fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, path = %self.path.display(), "couldn't remove a process group's record");
            }
        }
    }
}

/// Stops the process groups a dead daemon left in `socket_directory` and
/// removes their records.
///
/// A group whose leader is the process its record names, by pid and by
/// start time, is stopped. So is one whose leader is gone: what is left of
/// it, an MCP server say, still runs under the group's id, and no new
/// process can take that id while it does. When nothing is left the signal
/// finds nothing. A leader that runs but started at another time is some
/// other process, which took the pid since: its group is not signalled.
/// Nothing is signalled on a guess: a record from another boot is removed
/// unread against the pids of this one, and one whose leader the system
/// won't say anything about, or one read while the boot can't be told, is
/// kept for the next start. Groups get `SIGTERM`, a few seconds to end, then `SIGKILL`; the wait is
/// shared, so it blocks the daemon's startup for that long at most, however
/// many there are. What goes wrong is logged and the sweep goes on.
///
/// Call it only once the daemon holds the socket: until then another daemon
/// may be running, and these groups are its.
pub(crate) fn sweep(socket_directory: &Path) {
    sweep_with(
        socket_directory,
        Graces {
            term: TERM_GRACE,
            kill: KILL_GRACE,
        },
        &Probe::SYSTEM,
    );
}

/// What the sweep does with a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Stop the group, then remove the record.
    Stop(Pid),
    /// Remove the record and signal nothing.
    Drop,
    /// Leave the record for the next start: the system wouldn't say enough
    /// to tell whether signalling is safe.
    Keep,
}

fn sweep_with(socket_directory: &Path, graces: Graces, probe: &Probe) {
    let directory = socket_directory.join(DIRECTORY);
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return,
        Err(error) => {
            tracing::warn!(%error, directory = %directory.display(), "couldn't look for processes a crashed daemon left");
            return;
        }
    };
    let judged: Vec<(PathBuf, Verdict)> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .map(|path| {
            let verdict = judge(&path, probe);
            (path, verdict)
        })
        .collect();
    let leftovers: Vec<Pid> = judged
        .iter()
        .filter_map(|(_, verdict)| match verdict {
            Verdict::Stop(group) if exists(*group) => Some(*group),
            _ => None,
        })
        .collect();
    stop_all(&leftovers, graces);
    // Only now: a daemon that dies in the middle of this sweep leaves the
    // records for the next one.
    for (path, _) in judged
        .iter()
        .filter(|(_, verdict)| *verdict != Verdict::Keep)
    {
        if let Err(error) = fs::remove_file(path) {
            tracing::warn!(%error, path = %path.display(), "couldn't remove a process group's record");
        }
    }
}

/// What to do with the record at `path`.
fn judge(path: &Path, probe: &Probe) -> Verdict {
    let record = match fs::read(path)
        .map_err(|error| error.to_string())
        .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).map_err(|e| e.to_string()))
    {
        Ok(record) => record,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "ignored a record of a process group that couldn't be read");
            return Verdict::Drop;
        }
    };
    match (probe.boot)() {
        None => {
            tracing::warn!(
                group = record.group,
                "couldn't tell which boot this is; kept a record of a process group for the next start"
            );
            return Verdict::Keep;
        }
        // Its pids mean nothing now.
        Some(boot) if boot != record.boot => {
            tracing::info!(
                group = record.group,
                "a record of a process group is from another boot; removed it"
            );
            return Verdict::Drop;
        }
        Some(_) => {}
    }
    let Some(group) = record.target() else {
        tracing::warn!(
            group = record.group,
            "ignored a record of a process group that is not the daemon's to stop"
        );
        return Verdict::Drop;
    };
    match record.standing(probe) {
        // A leader that is gone can leave members, an MCP server say. No
        // pid is handed out while a process group of that id lives, so while
        // any member runs the id is still the old group's, and when none
        // does the signal finds nothing.
        Standing::Same | Standing::Gone => Verdict::Stop(group),
        Standing::Recycled => {
            tracing::info!(
                group = record.group,
                "a pid a leftover process group had is another process's now; left it alone"
            );
            Verdict::Drop
        }
        Standing::Unreadable => {
            tracing::warn!(
                group = record.group,
                "couldn't tell whether a leftover process group's leader is the one recorded; kept the record for the next start"
            );
            Verdict::Keep
        }
    }
}

/// Terminates `leftovers`, then kills what is still there after the grace.
fn stop_all(leftovers: &[Pid], graces: Graces) {
    if leftovers.is_empty() {
        return;
    }
    for &group in leftovers {
        tracing::warn!(
            group = group.as_raw_nonzero().get(),
            "a process group the last daemon left running; stopping it"
        );
        signal(group, Signal::TERM);
    }
    let survivors = wait_until_gone(leftovers, graces.term);
    for &group in &survivors {
        tracing::warn!(
            group = group.as_raw_nonzero().get(),
            "a leftover process group ignored SIGTERM; killing it"
        );
        signal(group, Signal::KILL);
    }
    for group in wait_until_gone(&survivors, graces.kill) {
        tracing::error!(
            group = group.as_raw_nonzero().get(),
            "a leftover process group is still there after SIGKILL"
        );
    }
}

/// Waits up to `grace` for every one of `groups` to end, and returns those
/// that haven't.
fn wait_until_gone(groups: &[Pid], grace: Duration) -> Vec<Pid> {
    let deadline = Instant::now() + grace;
    let mut standing = groups.to_vec();
    loop {
        standing.retain(|&group| exists(group));
        if standing.is_empty() || Instant::now() >= deadline {
            return standing;
        }
        sleep(POLL);
    }
}

/// Whether anything still runs in `group`.
fn exists(group: Pid) -> bool {
    !matches!(test_kill_process_group(group), Err(Errno::SRCH))
}

fn signal(group: Pid, signal: Signal) {
    if let Err(error) = kill_process_group(group, signal)
        && error != Errno::SRCH
    {
        tracing::warn!(%error, group = group.as_raw_nonzero().get(), ?signal, "couldn't signal a leftover process group");
    }
}

#[cfg(test)]
mod tests;
