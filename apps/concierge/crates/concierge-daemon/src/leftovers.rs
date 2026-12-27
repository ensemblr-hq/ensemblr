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
//! on both platforms. What tells a recorded group from one that took its id
//! since, and the stop itself, are `ensemblr_harness::leftovers`', which
//! Ensemblr's daemon shares (ADR 0203).

use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use ensemblr_harness::leftovers::{Graces, Probe, Record, Verdict, stop_judged};
use ensemblr_harness::{GroupLedger, Registration};

use ensemblr_host::replace::write_replacing;

/// The directory of records, inside the socket's.
const DIRECTORY: &str = "process-groups";

/// Where `record` lives in `directory`.
fn record_path(directory: &Path, record: &Record) -> PathBuf {
    directory.join(format!("{}.json", record.group))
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
        let path = record_path(&self.directory, &record);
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
        let bytes = serde_json::to_vec(record)?;
        write_replacing(path, &bytes, 0o600)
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
    sweep_with(socket_directory, Graces::SWEEP, &Probe::SYSTEM);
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
    stop_judged(&judged, graces);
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
    record.verdict(probe)
}

#[cfg(test)]
mod tests;
