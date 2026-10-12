//! Who is on the other end of a connection, for the requests only the
//! Concierge app may make: hosting Computer use's consent prompt and
//! overlay, answering the one and acknowledging the other (ADR 0022).
//!
//! A Task at Full access runs `claude` without a sandbox, and anything it
//! starts can reach `daemon.sock`. Every `claude`, and everything it starts,
//! descends from the daemon: each `claude` is the daemon's child. So a
//! process whose parents lead back to the daemon is a Task's, and the
//! daemon refuses it. When the daemon leads a session of its own, as a
//! systemd service does, a process in that session counts too: that
//! catches one that double-forked away from its `claude` to lose its
//! parent, unless it also started a session. A process the daemon can't
//! trace, because it exited or the system won't say, is refused as well.
//! Linux reads a process's parent and session from `/proc`, macOS from
//! `proc_pidinfo` and `getsid`.
//!
//! The daemon's own process passes: the integration tests run a client in
//! it, and no Task runs there.

use concierge_protocol::{Failure, FailureKind};

/// The most parents followed before giving up on a process.
const MAX_DEPTH: usize = 1024;

/// What a Task's process is told.
const TASK_PROCESS: &str = "A Task's own process can't answer Computer use's prompt or show its \
    overlay; only the Concierge app can.";
/// What a process the daemon can't trace is told.
const UNTRACEABLE: &str = "Concierge couldn't tell which process this connection comes from, so \
    it doesn't take Computer use answers from it.";

/// What matters here about a process, as `/proc/<pid>/stat` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stat {
    pub(crate) parent: i32,
    pub(crate) session: i32,
}

/// Whose a process is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Not the daemon's descendant.
    Outside,
    /// A descendant of the daemon, so a Task's.
    Task,
    /// It couldn't be traced.
    Unknown,
}

/// Refuses `peer`, the process id of a connection's client, unless it is
/// outside every Task.
pub(crate) fn may_host(peer: Option<i32>) -> Result<(), Failure> {
    let Some(peer) = peer else {
        return Err(Failure::new(FailureKind::InvalidRequest, UNTRACEABLE));
    };
    let daemon = i32::try_from(std::process::id()).unwrap_or(0);
    let session = rustix::process::getsid(None)
        .ok()
        .map(rustix::process::Pid::as_raw_nonzero)
        .map(i32::from)
        .filter(|session| *session == daemon);
    match verdict(peer, daemon, session, read_stat) {
        Verdict::Outside => Ok(()),
        Verdict::Task => {
            tracing::warn!(peer, "refused a Computer use answer from a Task's process");
            Err(Failure::new(FailureKind::InvalidRequest, TASK_PROCESS))
        }
        Verdict::Unknown => {
            tracing::warn!(
                peer,
                "refused a Computer use answer from a process it couldn't trace"
            );
            Err(Failure::new(FailureKind::InvalidRequest, UNTRACEABLE))
        }
    }
}

/// Whose `peer` is, given the daemon's process id, the session it leads if
/// it leads one, and a way to read a process's [`Stat`].
pub(crate) fn verdict(
    peer: i32,
    daemon: i32,
    daemon_session: Option<i32>,
    stat: impl Fn(i32) -> Option<Stat>,
) -> Verdict {
    if peer == daemon {
        return Verdict::Outside;
    }
    let Some(mut current) = stat(peer) else {
        return Verdict::Unknown;
    };
    if daemon_session == Some(current.session) {
        return Verdict::Task;
    }
    for _ in 0..MAX_DEPTH {
        if current.parent == daemon {
            return Verdict::Task;
        }
        // Init, or the kernel: the top, and the daemon wasn't on the way.
        if current.parent <= 1 {
            return Verdict::Outside;
        }
        let Some(parent) = stat(current.parent) else {
            return Verdict::Unknown;
        };
        current = parent;
    }
    Verdict::Unknown
}

/// `pid`'s parent and session, or `None` when it can't be read.
fn read_stat(pid: i32) -> Option<Stat> {
    platform::read_stat(pid)
}

/// The parent and session from a `/proc/<pid>/stat` line. The command name
/// in parentheses may hold spaces and parentheses itself, so the fields
/// are counted from the last `)`.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_stat(line: &str) -> Option<Stat> {
    let (_, rest) = line.rsplit_once(')')?;
    // state, ppid, pgrp, session, …
    let mut fields = rest.split_whitespace().skip(1);
    let parent = fields.next()?.parse().ok()?;
    let _group = fields.next()?;
    let session = fields.next()?.parse().ok()?;
    Some(Stat { parent, session })
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{Stat, parse_stat};

    /// `/proc/<pid>/stat`, read.
    pub(super) fn read_stat(pid: i32) -> Option<Stat> {
        parse_stat(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::mem::size_of;

    use rustix::process::{Pid, getsid};

    use super::Stat;

    /// The parent from `proc_pidinfo`'s short BSD info, which it gives for
    /// another user's process too (as a root-owned `login` above a
    /// terminal's shell), the session from `getsid`. A session `getsid` won't tell isn't the daemon's: it
    /// refuses only a process outside the caller's session, so that one
    /// reads as 0, which no session is.
    #[expect(
        unsafe_code,
        reason = "proc_pidinfo is the only way to read another process's parent on macOS"
    )]
    pub(super) fn read_stat(pid: i32) -> Option<Stat> {
        let size = i32::try_from(size_of::<libc::proc_bsdshortinfo>()).ok()?;
        // SAFETY: `proc_bsdshortinfo` is plain integers and byte arrays,
        // for which all zeroes is a valid value.
        let mut info: libc::proc_bsdshortinfo = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is a live, writable `proc_bsdshortinfo` of `size`
        // bytes, which is the buffer `PROC_PIDT_SHORTBSDINFO` fills.
        let written = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDT_SHORTBSDINFO,
                0,
                (&raw mut info).cast(),
                size,
            )
        };
        if written != size {
            return None;
        }
        let parent = i32::try_from(info.pbsi_ppid).ok()?;
        let session =
            getsid(Some(Pid::from_raw(pid)?)).map_or(0, |session| session.as_raw_nonzero().get());
        Some(Stat { parent, session })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{Stat, Verdict, parse_stat, verdict};

    const DAEMON: i32 = 100;

    /// A process table: pid → (parent, session).
    fn table(entries: &[(i32, i32, i32)]) -> impl Fn(i32) -> Option<Stat> {
        let map: HashMap<i32, Stat> = entries
            .iter()
            .map(|&(pid, parent, session)| (pid, Stat { parent, session }))
            .collect();
        move |pid| map.get(&pid).copied()
    }

    #[test]
    fn a_stat_line_names_its_parent_and_session_whatever_the_command() {
        let line = "4242 (claude (x) y) S 4200 4242 4100 0 -1 4194560 100 0 0 0";
        assert_eq!(
            parse_stat(line),
            Some(Stat {
                parent: 4200,
                session: 4100
            })
        );
        assert_eq!(parse_stat("4242 (claude"), None);
        assert_eq!(parse_stat("4242 (claude) S x"), None);
    }

    #[test]
    fn the_app_started_by_the_desktop_is_outside() {
        // concierge-linux ← systemd --user ← init.
        let stat = table(&[(500, 400, 500), (400, 1, 400)]);
        assert_eq!(verdict(500, DAEMON, Some(DAEMON), stat), Verdict::Outside);
    }

    #[test]
    fn anything_claude_starts_is_a_tasks() {
        // bash ← claude ← daemon.
        let stat = table(&[(700, 600, 650), (600, DAEMON, 650)]);
        assert_eq!(verdict(700, DAEMON, None, &stat), Verdict::Task);
        assert_eq!(verdict(600, DAEMON, None, &stat), Verdict::Task);
    }

    #[test]
    fn an_orphan_left_in_the_daemons_session_is_a_tasks() {
        // Double-forked away from its claude, now a child of init.
        let stat = table(&[(800, 1, DAEMON)]);
        assert_eq!(verdict(800, DAEMON, Some(DAEMON), &stat), Verdict::Task);
        // A daemon that doesn't lead its session can't tell.
        assert_eq!(verdict(800, DAEMON, None, &stat), Verdict::Outside);
    }

    #[test]
    fn a_process_that_cant_be_traced_is_unknown() {
        assert_eq!(verdict(900, DAEMON, None, table(&[])), Verdict::Unknown);
        // Its parent vanished on the way up.
        let stat = table(&[(900, 901, 900)]);
        assert_eq!(verdict(900, DAEMON, None, stat), Verdict::Unknown);
        // A loop in the table never reaches the top.
        let stat = table(&[(902, 903, 902), (903, 902, 902)]);
        assert_eq!(verdict(902, DAEMON, None, stat), Verdict::Unknown);
    }

    #[test]
    fn this_process_reads_with_its_real_parent_and_session() {
        let own = i32::try_from(std::process::id()).unwrap();
        let parent = rustix::process::getppid().map_or(0, |pid| pid.as_raw_nonzero().get());
        let session = rustix::process::getsid(None)
            .unwrap()
            .as_raw_nonzero()
            .get();

        assert_eq!(super::read_stat(own), Some(Stat { parent, session }));
        // Init or launchd, which belongs to root.
        assert_eq!(super::read_stat(1).map(|stat| stat.parent), Some(0));
        assert_eq!(super::read_stat(i32::MAX), None);
    }

    #[test]
    fn the_daemons_own_process_passes() {
        assert_eq!(
            verdict(DAEMON, DAEMON, Some(DAEMON), table(&[])),
            Verdict::Outside
        );
    }
}
