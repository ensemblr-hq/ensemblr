//! The process groups a dead daemon left running, and how the next daemon
//! stops them without hitting a process that took a pid since (ADR 0080,
//! ADR 0203).
//!
//! Each daemon keeps its [`Record`]s where it likes, Concierge in files and
//! Ensemblr in its store, and writes one when a [`GroupLedger`] is told of
//! a group. At start it judges each with [`Record::verdict`] and stops the
//! groups that earn it with [`stop_all`].
//!
//! [`GroupLedger`]: crate::GroupLedger

mod boot;
mod start_time;

use std::thread::sleep;
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{
    Pid, Signal, getpgrp, kill_process_group, test_kill_process, test_kill_process_group,
};
use serde::{Deserialize, Serialize};

/// How long a group gets to end after `SIGTERM`, all groups together.
const TERM_GRACE: Duration = Duration::from_secs(3);

/// How long a group gets to end after `SIGKILL`, all groups together. It
/// only waits for the kernel; one that outlasts it is stuck in the kernel.
const KILL_GRACE: Duration = Duration::from_secs(1);

/// How often a stopping group is looked at.
const POLL: Duration = Duration::from_millis(25);

/// Which boot of the machine this is: a token that is the same all through
/// one boot and differs between boots, or `None` if the system won't say.
#[must_use]
pub fn boot_id() -> Option<String> {
    boot::id()
}

/// When the process `pid` started, in whatever spelling the platform gives,
/// or `None` if there is no such process or the system won't say.
#[must_use]
pub fn start_time(pid: u32) -> Option<String> {
    start_time::of(pid)
}

/// How long each signal gets before the next one.
#[derive(Debug, Clone, Copy)]
pub struct Graces {
    /// After `SIGTERM`.
    pub term: Duration,
    /// After `SIGKILL`.
    pub kill: Duration,
}

impl Graces {
    /// A daemon's sweep at start.
    pub const SWEEP: Self = Self {
        term: TERM_GRACE,
        kill: KILL_GRACE,
    };
}

/// What a sweep asks the system, so tests can make it fail.
#[derive(Debug, Clone, Copy)]
pub struct Probe {
    /// [`boot_id`].
    pub boot: fn() -> Option<String>,
    /// [`start_time`].
    pub start_time: fn(u32) -> Option<String>,
    /// Whether the system says, for certain, that no process has this pid.
    pub is_gone: fn(u32) -> bool,
}

impl Probe {
    /// The system itself.
    pub const SYSTEM: Self = Self {
        boot: boot::id,
        start_time: start_time::of,
        is_gone: no_such_process,
    };
}

/// Whether `pid` is certainly nobody's: `kill(pid, 0)` says `ESRCH`. Any
/// other answer, an error included, is not certain.
#[must_use]
pub fn no_such_process(pid: u32) -> bool {
    i32::try_from(pid)
        .ok()
        .and_then(Pid::from_raw)
        .is_some_and(|pid| test_kill_process(pid) == Err(Errno::SRCH))
}

/// What a ledger writes for one process: its process group, which is its
/// leader's pid, when that leader started and which boot of the machine
/// that was. A pid alone can belong to another process by the next daemon's
/// time, and so can a pid and a start time from another boot, which the
/// records outlive on macOS; the three can't.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The group, its leader's pid.
    pub group: u32,
    /// When the leader started.
    pub started: String,
    /// Which boot that was.
    pub boot: String,
}

impl Record {
    /// The record of `group` as it runs now, or `None` if its leader is
    /// gone or the system won't say when it started or which boot this is.
    #[must_use]
    pub fn of(group: u32) -> Option<Self> {
        Some(Self {
            group,
            started: start_time::of(group)?,
            boot: boot::id()?,
        })
    }

    /// Whether the group's leader is still the process the record is of.
    /// A leader the system can't be read about is not gone: that takes the
    /// system saying so.
    #[must_use]
    pub fn standing(&self, probe: &Probe) -> Standing {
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

    /// What a sweep does with the record.
    ///
    /// A group whose leader is the process the record names, by pid and by
    /// start time, is stopped. So is one whose leader is gone: what is left
    /// of it, an MCP server say, still runs under the group's id, and no
    /// new process can take that id while it does. A leader that runs but
    /// started at another time is some other process: its group is not
    /// signalled. Nothing is signalled on a guess: a record from another
    /// boot is dropped unread against the pids of this one, and one whose
    /// leader the system won't say anything about, or one read while the
    /// boot can't be told, is kept for the next start.
    #[must_use]
    pub fn verdict(&self, probe: &Probe) -> Verdict {
        match (probe.boot)() {
            None => {
                tracing::warn!(
                    group = self.group,
                    "couldn't tell which boot this is; kept a record of a process group for the next start"
                );
                return Verdict::Keep;
            }
            // Its pids mean nothing now.
            Some(boot) if boot != self.boot => {
                tracing::info!(
                    group = self.group,
                    "a record of a process group is from another boot; removed it"
                );
                return Verdict::Drop;
            }
            Some(_) => {}
        }
        let Some(group) = self.target() else {
            tracing::warn!(
                group = self.group,
                "ignored a record of a process group that is not the daemon's to stop"
            );
            return Verdict::Drop;
        };
        match self.standing(probe) {
            Standing::Same | Standing::Gone => Verdict::Stop(group),
            Standing::Recycled => {
                tracing::info!(
                    group = self.group,
                    "a pid a leftover process group had is another process's now; left it alone"
                );
                Verdict::Drop
            }
            Standing::Unreadable => {
                tracing::warn!(
                    group = self.group,
                    "couldn't tell whether a leftover process group's leader is the one recorded; kept the record for the next start"
                );
                Verdict::Keep
            }
        }
    }
}

/// What became of the process a record names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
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

/// What a sweep does with a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Stop the group, then remove the record.
    Stop(Pid),
    /// Remove the record and signal nothing.
    Drop,
    /// Leave the record for the next start: the system wouldn't say enough
    /// to tell whether signalling is safe.
    Keep,
}

/// Stops the group of every [`Verdict::Stop`] among `judged` that still has
/// anything in it, with [`stop_all`]. What each verdict is about, a file or
/// a row, is the ledger's.
pub fn stop_judged<T>(judged: &[(T, Verdict)], graces: Graces) {
    let leftovers: Vec<Pid> = judged
        .iter()
        .filter_map(|(_, verdict)| match verdict {
            Verdict::Stop(group) if exists(*group) => Some(*group),
            _ => None,
        })
        .collect();
    stop_all(&leftovers, graces);
}

/// Terminates `leftovers`, then kills what is still there after the grace.
/// The wait is shared, so it takes `graces` at most however many there are.
pub fn stop_all(leftovers: &[Pid], graces: Graces) {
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

/// Whether `group` is empty by the end of `grace`. It is looked at every
/// [`POLL`]; a caller that signals it when this says no does so right after
/// a look found it, so the id is never signalled long after it emptied and
/// could be another group's.
pub async fn empties_within(group: Pid, grace: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + grace;
    while exists(group) {
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(POLL).await;
    }
    true
}

/// Whether anything still runs in `group`.
#[must_use]
pub fn exists(group: Pid) -> bool {
    !matches!(test_kill_process_group(group), Err(Errno::SRCH))
}

fn signal(group: Pid, signal: Signal) {
    if let Err(error) = kill_process_group(group, signal)
        && error != Errno::SRCH
    {
        tracing::warn!(%error, group = group.as_raw_nonzero().get(), ?signal, "couldn't signal a leftover process group");
    }
}
