//! The socket is the single instance: a 0700 directory of this user's, a
//! lock beside the socket that only one daemon holds, a stale socket
//! cleared, a live one refused, the socket made 0600, and every peer
//! checked to be this user (as Concierge's `socket.rs`).

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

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

/// Makes the socket's directory private and takes the lock beside the
/// socket, `<socket>.lock`, which the daemon holds until it exits. Taken
/// before the stale socket is cleared, so two daemons starting at once
/// can't both clear and bind it.
pub(crate) fn lock(socket: &Path) -> Result<File, StartError> {
    let directory = socket
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .ok_or_else(|| StartError::Directory {
            path: socket.to_owned(),
            source: io::Error::from(ErrorKind::InvalidInput),
        })?;
    prepare_directory(directory)?;
    let path = lock_path(socket);
    let failed = |source| StartError::Directory {
        path: path.clone(),
        source,
    };
    match lock_file(&path) {
        Ok(file) => Ok(file),
        Err(error) if error.kind() == ErrorKind::WouldBlock => Err(StartError::InUse {
            socket: socket.to_owned(),
        }),
        Err(error) => Err(failed(error)),
    }
}

/// Opens and exclusively locks `path`, returning the file that holds the lock.
fn lock_file(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(SOCKET_MODE)
        .open(path)?;
    flock(&file, FlockOperation::NonBlockingLockExclusive)?;
    Ok(file)
}

/// Locks `data_dir` before opening the store. Shutdown keeps it through store
/// closure or process exit, including when another daemon uses a different socket.
pub(crate) fn lock_data(data_dir: &Path) -> Result<File, StartError> {
    fs::create_dir_all(data_dir).map_err(|source| StartError::Directory {
        path: data_dir.to_owned(),
        source,
    })?;
    let path = data_dir.join("daemon.lock");
    match lock_file(&path) {
        Ok(file) => Ok(file),
        Err(error) if error.kind() == ErrorKind::WouldBlock => Err(StartError::DataInUse {
            path: data_dir.to_owned(),
        }),
        Err(source) => Err(StartError::Directory { path, source }),
    }
}

/// Releases [`lock`]'s lock. Closing the file isn't enough: a child forked
/// a moment ago holds a copy of the descriptor until it execs, and with it
/// the lock, so a daemon started right after would find it taken.
pub(crate) fn unlock(file: &File) {
    if let Err(error) = flock(file, FlockOperation::Unlock) {
        tracing::warn!(%error, "couldn't release the socket's lock");
    }
}

/// `<socket>.lock`.
fn lock_path(socket: &Path) -> PathBuf {
    let mut name = socket.file_name().unwrap_or_default().to_owned();
    name.push(".lock");
    socket.with_file_name(name)
}

/// Clears a stale socket left by a daemon that died, listens, and makes
/// the socket private. Call it holding [`lock`].
pub(crate) fn listen(socket: &Path) -> Result<UnixListener, StartError> {
    clear_stale(socket)?;
    let listen_error = |source: io::Error| {
        if source.kind() == ErrorKind::AddrInUse {
            StartError::InUse {
                socket: socket.to_owned(),
            }
        } else {
            StartError::Listen {
                socket: socket.to_owned(),
                source,
            }
        }
    };
    let listener = UnixListener::bind(socket).map_err(listen_error)?;
    fs::set_permissions(socket, Permissions::from_mode(SOCKET_MODE)).map_err(listen_error)?;
    Ok(listener)
}

/// [`listen`] for a second socket of the daemon's, the Fleet's tunnel
/// (ADR 0195): its directory is made private first. The daemon's own
/// [`lock`] already guards the pair, so a socket here that something
/// answers on can only be another daemon's.
pub(crate) fn listen_beside(socket: &Path) -> Result<UnixListener, StartError> {
    if let Some(directory) = socket
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
    {
        prepare_directory(directory)?;
    }
    listen(socket)
}

/// Creates `directory` with mode 0700, or checks that the one there belongs
/// to this user and makes it 0700.
fn prepare_directory(directory: &Path) -> Result<(), StartError> {
    ensemblr_protocol::places::prepare_socket_directory(directory).map_err(|source| {
        StartError::Directory {
            path: directory.to_owned(),
            source,
        }
    })
}

/// Removes a socket nobody answers on. A socket somebody answers on means
/// another daemon runs.
fn clear_stale(socket: &Path) -> Result<(), StartError> {
    let failed = |source| StartError::Listen {
        socket: socket.to_owned(),
        source,
    };
    let metadata = match fs::symlink_metadata(socket) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(failed(error)),
    };
    if !metadata.file_type().is_socket() {
        return Err(StartError::Occupied {
            socket: socket.to_owned(),
        });
    }
    if std::os::unix::net::UnixStream::connect(socket).is_ok() {
        return Err(StartError::InUse {
            socket: socket.to_owned(),
        });
    }
    tracing::info!(socket = %socket.display(), "removing the socket a previous daemon left behind");
    fs::remove_file(socket).map_err(failed)
}

/// Whether the process on the other end of `stream` runs as this user:
/// `SO_PEERCRED` on Linux, `getpeereid` on macOS. Every connection is
/// checked before its handshake, on top of the private directory.
pub(crate) fn is_same_user(stream: &UnixStream) -> bool {
    admits(
        stream.peer_cred().map(|credentials| credentials.uid()),
        own_uid(),
    )
}

/// Whether a client whose user id reads `peer` may talk to a daemon that
/// runs as `own`. Credentials that can't be read refuse it.
fn admits(peer: io::Result<u32>, own: u32) -> bool {
    match peer {
        Ok(uid) => uid == own,
        Err(error) => {
            tracing::warn!(%error, "couldn't read a client's credentials; refusing it");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    use tokio::net::UnixStream;

    use super::{StartError, admits, is_same_user, listen, lock, unlock};

    #[tokio::test]
    async fn the_socket_directory_and_the_socket_are_private_to_the_user() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("run");
        let socket = directory.join("daemon.sock");

        let _lock = lock(&socket).unwrap();
        let _listener = listen(&socket).unwrap();

        assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(&socket).unwrap().mode() & 0o777, 0o600);
        let lock_file = directory.join("daemon.sock.lock");
        assert_eq!(fs::metadata(lock_file).unwrap().mode() & 0o777, 0o600);
    }

    #[test]
    fn an_open_directory_is_closed_down_before_the_socket_goes_in() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("run");
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, Permissions::from_mode(0o755)).unwrap();

        let _lock = lock(&directory.join("daemon.sock")).unwrap();

        assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
    }

    #[test]
    fn a_symlinked_directory_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = root.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        let directory = root.path().join("run");
        std::os::unix::fs::symlink(&elsewhere, &directory).unwrap();

        let error = lock(&directory.join("daemon.sock")).unwrap_err();

        assert!(matches!(error, StartError::Directory { .. }), "{error:?}");
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    }

    #[test]
    fn only_one_holder_of_the_lock_at_a_time() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("run").join("daemon.sock");

        let first = lock(&socket).unwrap();
        let error = lock(&socket).unwrap_err();
        assert!(matches!(error, StartError::InUse { .. }), "{error:?}");

        drop(first);
        let _second = lock(&socket).unwrap();
    }

    #[test]
    fn an_unlocked_lock_is_free_while_a_child_still_holds_a_copy() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("run").join("daemon.sock");
        let first = lock(&socket).unwrap();
        // What a child forked but not yet exec'd holds.
        let copy = first.try_clone().unwrap();

        unlock(&first);
        drop(first);

        let _second = lock(&socket).unwrap();
        drop(copy);
    }

    #[tokio::test]
    async fn a_stale_socket_is_replaced_and_a_live_one_is_not() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("run").join("daemon.sock");
        let _lock = lock(&socket).unwrap();

        let first = listen(&socket).unwrap();
        let error = listen(&socket).unwrap_err();
        assert!(matches!(error, StartError::InUse { .. }), "{error:?}");

        drop(first);
        let _second = listen(&socket).unwrap();
    }

    #[test]
    fn only_a_client_running_as_the_daemons_user_is_admitted() {
        assert!(admits(Ok(501), 501));
        assert!(!admits(Ok(0), 501));
        assert!(!admits(Ok(502), 501));
        assert!(!admits(Err(std::io::Error::other("no credentials")), 501));
    }

    #[tokio::test]
    async fn a_client_of_the_same_user_is_admitted() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("run").join("daemon.sock");
        let _lock = lock(&socket).unwrap();
        let listener = listen(&socket).unwrap();

        let _client = UnixStream::connect(&socket).await.unwrap();
        let (accepted, _) = listener.accept().await.unwrap();

        assert!(is_same_user(&accepted));
    }

    #[tokio::test]
    async fn a_file_in_the_sockets_place_is_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("run").join("daemon.sock");
        let _lock = lock(&socket).unwrap();
        fs::write(&socket, "keep me").unwrap();

        let error = listen(&socket).unwrap_err();

        assert!(matches!(error, StartError::Occupied { .. }), "{error:?}");
        assert_eq!(fs::read_to_string(&socket).unwrap(), "keep me");
    }
}
