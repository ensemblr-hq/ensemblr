//! The instance lock beside the daemon's socket: who holds it, whether that
//! holder is the update candidate, and whether a daemon serves afterwards.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::App;

use super::host::{Host, words};

/// The gap between two polls of the process table or the socket.
pub(super) const POLL: Duration = Duration::from_millis(100);

/// Polls to wait for a signalled candidate to release the lock: four seconds.
const RELEASE_POLLS: u32 = 40;

/// Polls to wait for the restored daemon to accept connections: ten seconds.
const SERVING_POLLS: u32 = 100;

/// The daemon this update installs and the one it replaces, as the watchdog
/// knows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Identity {
    pub(super) app: App,
    pub(super) install: PathBuf,
    /// The staged version. Empty when the holder of this identity may never
    /// be signalled.
    pub(super) candidate: String,
    /// The running version the update replaces, which a rollback restores.
    pub(super) old: String,
}

/// The lock both daemons hold beside `socket`: `<socket>.lock`.
pub(super) fn lock_path(socket: &Path) -> PathBuf {
    let mut name = socket.as_os_str().to_owned();
    name.push(".lock");
    PathBuf::from(name)
}

/// Whether a process, shown by `ps` as `<uid> <command line>`, is this app's
/// daemon run by `uid`: its command line names the installed path or the
/// app's daemon binary. A lock holder is never signalled on the lock alone.
pub(super) fn is_candidate(identity: &Identity, uid: u32, shown: &str) -> bool {
    let shown = shown.trim();
    let Some((owner, line)) = shown.split_once(char::is_whitespace) else {
        return false;
    };
    owner.parse::<u32>().ok() == Some(uid)
        && (line.contains(identity.install.to_string_lossy().as_ref())
            || line.contains(&format!("{}-daemon", identity.app.as_str())))
}

/// Stops every other process that holds the instance lock, but only the
/// update candidate: the lock file must name that process and the staged
/// version, and `ps` must show this app's daemon run by this user. The holder
/// gets SIGTERM, then SIGKILL after four seconds if the same checks still
/// hold. A holder the lock file doesn't name, or one that runs the old
/// version, is never signalled. Returns whether the restored version already holds the lock.
///
/// # Errors
///
/// A holder is not the candidate, its identity is unreadable, or a candidate
/// would not release the lock.
pub(super) fn stop_candidate(
    host: &dyn Host,
    identity: &Identity,
    socket: &Path,
) -> io::Result<bool> {
    let lock = lock_path(socket);
    let mut restored = false;
    for pid in host.lock_holders(&lock)? {
        if pid == host.pid() {
            continue;
        }
        let Some(held) = host.lock_identity(&lock) else {
            return Err(io::Error::other(format!(
                "process {pid} holds the instance lock and its lock file names no daemon"
            )));
        };
        if held.pid == pid && held.version == identity.old {
            restored = true;
            continue;
        }
        if !candidate_holds(host, identity, &lock, pid) {
            return Err(io::Error::other(format!(
                "process {pid} holds the instance lock and is not the update candidate"
            )));
        }
        host.terminate(pid, false)?;
        if !released(host, &lock, pid)? {
            if !candidate_holds(host, identity, &lock, pid) {
                continue;
            }
            host.terminate(pid, true)?;
            if !released(host, &lock, pid)? {
                return Err(io::Error::other(format!(
                    "process {pid} would not release the instance lock"
                )));
            }
        }
    }
    Ok(restored)
}

/// Whether `pid` holds `lock` as the staged candidate: the lock file names
/// this pid and the staged version, and `ps` shows this app's daemon run by
/// this user.
fn candidate_holds(host: &dyn Host, identity: &Identity, lock: &Path, pid: u32) -> bool {
    let named = host.lock_identity(lock).is_some_and(|held| {
        held.pid == pid && !identity.candidate.is_empty() && held.version == identity.candidate
    });
    named
        && host
            .lock_holders(lock)
            .is_ok_and(|holders| holders.contains(&pid))
        && host
            .run(
                "ps",
                &words(&["-o", "uid=", "-o", "args=", "-p", &pid.to_string()]),
            )
            .is_ok_and(|shown| is_candidate(identity, host.uid(), &shown))
}

/// Polls until `pid` no longer holds `lock`.
fn released(host: &dyn Host, lock: &Path, pid: u32) -> io::Result<bool> {
    for _ in 0..RELEASE_POLLS {
        if !host.lock_holders(lock)?.contains(&pid) {
            return Ok(true);
        }
        host.pause(POLL);
    }
    Ok(false)
}

/// Polls until the restored daemon serves: it accepts connections on
/// `socket`, and the lock file names a holder of the replaced version.
///
/// # Errors
///
/// No such daemon served within ten seconds.
pub(super) fn await_serving(host: &dyn Host, identity: &Identity, socket: &Path) -> io::Result<()> {
    let lock = lock_path(socket);
    for _ in 0..SERVING_POLLS {
        if host.serving(socket) && restored_holds(host, identity, &lock) {
            return Ok(());
        }
        host.pause(POLL);
    }
    Err(io::Error::other("the restored daemon is not serving"))
}

/// Whether the lock file names a live holder of the replaced version.
fn restored_holds(host: &dyn Host, identity: &Identity, lock: &Path) -> bool {
    host.lock_identity(lock).is_some_and(|held| {
        held.version == identity.old
            && host
                .lock_holders(lock)
                .is_ok_and(|holders| holders.contains(&held.pid))
    })
}
