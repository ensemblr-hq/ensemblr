//! The instance lock beside the daemon's socket: who holds it, whether that
//! holder is the update candidate, and whether a daemon serves afterwards.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::App;

use super::host::{Host, Process};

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

/// Whether the kernel names this user's bundled daemon as the executable.
pub(super) fn is_candidate(identity: &Identity, uid: u32, process: &Process) -> bool {
    if process.uid != uid {
        return false;
    }
    let exe = &process.exe;
    let name = format!("{}-daemon", identity.app.as_str());
    let installed = super::bundle_daemon(identity.app, &identity.install);
    if exe == &installed || exe == &identity.install {
        return true;
    }
    if exe.ends_with(Path::new("usr/bin").join(&name)) {
        return exe
            .ancestors()
            .nth(3)
            .and_then(Path::file_name)
            .is_some_and(|root| root.as_encoded_bytes().starts_with(b".mount_"));
    }
    exe.ends_with(Path::new("Contents/MacOS").join(name))
        && exe
            .ancestors()
            .nth(3)
            .and_then(super::installed_bundle)
            .is_some_and(|install| install == identity.install)
}

/// Stops the verified candidate holding the instance lock. A disappearing or
/// changing holder is read again. A restored daemon already holding the lock
/// is left in place.
pub(super) fn stop_candidate(
    host: &dyn Host,
    identity: &Identity,
    socket: &Path,
) -> io::Result<bool> {
    let lock = lock_path(socket);
    for _ in 0..RELEASE_POLLS {
        let holders = host.lock_holders(&lock)?;
        let Some(pid) = holders.into_iter().find(|pid| *pid != host.pid()) else {
            return Ok(false);
        };
        let held = host.lock_identity(&lock);
        if held
            .as_ref()
            .is_some_and(|held| held.pid == pid && held.version == identity.old)
        {
            return Ok(true);
        }
        if signal_candidate(host, identity, &lock, pid, false)?
            && !released(host, &lock, pid)?
            && signal_candidate(host, identity, &lock, pid, true)?
            && !released(host, &lock, pid)?
        {
            return Err(io::Error::other(format!(
                "process {pid} would not release the instance lock"
            )));
        }
        host.pause(POLL);
    }
    let holders = host.lock_holders(&lock)?;
    if let Some(pid) = holders.into_iter().find(|pid| *pid != host.pid()) {
        return Err(io::Error::other(format!(
            "process {pid} holds the instance lock and is not the update candidate"
        )));
    }
    Ok(false)
}

/// Checks the actual owner, recorded candidate version and executable before signalling.
fn signal_candidate(
    host: &dyn Host,
    identity: &Identity,
    lock: &Path,
    pid: u32,
    force: bool,
) -> io::Result<bool> {
    host.terminate(pid, force, &|process| {
        Ok(is_candidate(identity, host.uid(), process)
            && host.lock_identity(lock).is_some_and(|held| {
                held.pid == pid
                    && !identity.candidate.is_empty()
                    && held.version == identity.candidate
            })
            && host.lock_holders(lock)?.contains(&pid))
    })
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
