//! The socket is the single instance: a 0700 directory of this user's, a
//! lock beside the socket that only one daemon holds, a stale socket
//! cleared, a live one refused, the socket made 0600, and every peer
//! checked to be this user (as Concierge's `socket.rs`).

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

use ensemblr_core::paths::socket_lock_path;

use rustix::fs::{FlockOperation, flock};
use tokio::net::{UnixListener, UnixStream};

use crate::shared::StartError;

/// The socket itself, and its lock: the user alone may connect. The
/// directory already keeps everyone else out; this is a second lock on the
/// same door.
const SOCKET_MODE: u32 = 0o600;

/// This process's user id.
fn own_uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// A daemon lock that releases even when a forked child still holds the descriptor.
#[derive(Debug)]
pub(crate) struct Lock(File);

impl Drop for Lock {
    /// Unlocks this file before its descriptor closes.
    fn drop(&mut self) {
        if let Err(error) = flock(&self.0, FlockOperation::Unlock) {
            tracing::warn!(%error, "couldn't release the daemon lock");
        }
    }
}

/// Makes the socket's directory private and takes the lock beside the
/// socket, `<socket>.lock`, which the daemon holds until it exits. Taken
/// before the stale socket is cleared, so two daemons starting at once
/// can't both clear and bind it.
pub(crate) fn lock(socket: &Path) -> Result<Lock, StartError> {
    let directory = socket
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .ok_or_else(|| StartError::Directory {
            path: socket.to_owned(),
            source: io::Error::from(ErrorKind::InvalidInput),
        })?;
    prepare_directory(directory)?;
    let path = socket_lock_path(socket);
    let failed = |source| StartError::Directory {
        path: path.clone(),
        source,
    };
    match lock_file(&path) {
        Ok(lock) => {
            ensemblr_update::daemon::record_instance(&lock.0, env!("CARGO_PKG_VERSION"))
                .map_err(failed)?;
            Ok(lock)
        }
        Err(error) if error.kind() == ErrorKind::WouldBlock => Err(StartError::InUse {
            socket: socket.to_owned(),
        }),
        Err(error) => Err(failed(error)),
    }
}

/// Opens and exclusively locks the file at `path`, returning its guard.
fn lock_file(path: &Path) -> io::Result<Lock> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(SOCKET_MODE)
        .custom_flags(
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                .bits()
                .cast_signed(),
        )
        .open(path)?;
    flock(&file, FlockOperation::NonBlockingLockExclusive)?;
    Ok(Lock(file))
}

/// Locks `data_dir` before opening the store. Shutdown keeps it through store
/// closure or process exit, including when another daemon uses a different socket.
pub(crate) fn lock_data(data_dir: &Path) -> Result<Lock, StartError> {
    fs::create_dir_all(data_dir).map_err(|source| StartError::Directory {
        path: data_dir.to_owned(),
        source,
    })?;
    let path = data_dir.join("daemon.lock");
    match lock_file(&path) {
        Ok(file) => Ok(file),
        Err(error) if error.kind() == ErrorKind::WouldBlock => Err(StartError::DataInUse {
            path: data_dir.to_owned(),
