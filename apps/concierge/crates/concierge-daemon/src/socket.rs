//! The socket clients connect to, in a directory only the user can enter.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{
    DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt as _, PermissionsExt,
};
use std::path::{Path, PathBuf};

use tokio::net::{UnixListener, UnixStream};

/// The socket's directory: the user alone may list or enter it.
const DIRECTORY_MODE: u32 = 0o700;
/// The socket itself: the user alone may connect. The directory already
/// keeps everyone else out; this is a second lock on the same door.
const SOCKET_MODE: u32 = 0o600;

/// Why the socket couldn't be set up.
#[derive(Debug, thiserror::Error)]
pub enum SocketError {
    /// The socket path has no parent directory.
    #[error("{} isn't a path a socket can have", .0.display())]
    NoDirectory(PathBuf),
    /// The directory couldn't be made, read or made private.
    #[error("couldn't prepare {}", path.display())]
    Directory {
        /// The directory.
        path: PathBuf,
        /// What went wrong.
        #[source]
        source: io::Error,
    },
    /// The directory belongs to someone else, or isn't a directory.
    #[error("{} isn't a directory of this user's; refusing to put the socket there", .0.display())]
    Untrusted(PathBuf),
    /// Another daemon already answers on the socket.
    #[error("another Concierge daemon is already running on {}", .0.display())]
    InUse(PathBuf),
    /// Another socket's daemon already owns this history store.
    #[error("another Concierge daemon is using the data directory {}", .0.display())]
    DataInUse(PathBuf),
    /// The data lock could not be opened or taken.
    #[error("couldn't lock the data directory {}", path.display())]
    DataLock {
        /// The canonical data directory.
        path: PathBuf,
        /// What went wrong.
        #[source]
        source: io::Error,
    },
    /// Something that isn't a socket is in the way.
    #[error("{} exists and isn't a socket", .0.display())]
    Occupied(PathBuf),
    /// The socket couldn't be bound or made private.
    #[error("couldn't listen on {}", path.display())]
    Bind {
        /// The socket.
        path: PathBuf,
        /// What went wrong.
        #[source]
        source: io::Error,
    },
}

/// This process's user id.
pub(crate) fn own_uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// The socket the daemon listens on, and the lock that makes it the only
/// daemon on that path while it lives.
#[derive(Debug)]
pub(crate) struct Listening {
    pub(crate) listener: UnixListener,
    lock: File,
}

impl Listening {
    /// A second handle on the lock, which holds it while either lives: the
    /// daemon keeps one past the listener until its socket is removed, so a
    /// daemon started meanwhile can't bind a socket this one then deletes.
    pub(crate) fn held_lock(&self, socket: &Path) -> Result<File, SocketError> {
        // An `flock`, which a duplicated descriptor shares.
        self.lock.try_clone().map_err(|source| SocketError::Bind {
            path: socket.to_owned(),
            source,
        })
    }
}

/// Makes the socket's directory private, takes the lock beside the socket,
/// clears a stale socket left by a daemon that died, and listens. The lock
/// keeps a second daemon started at the same moment from taking the
/// socket of one that hasn't bound it yet.
pub(crate) fn listen(path: &Path) -> Result<Listening, SocketError> {
    listen_locked(path, lock(path)?)
}

/// Makes the directory of `socket` private and takes its instance lock.
/// The descriptor closes on exec, and the private directory keeps anyone
/// else from putting a link in its place.
///
/// # Errors
///
/// A directory or lock error, or another daemon already holds the lock.
pub(crate) fn lock(socket: &Path) -> Result<File, SocketError> {
    let directory = socket
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .ok_or_else(|| SocketError::NoDirectory(socket.to_owned()))?;
    prepare_directory(directory)?;
    let mut name = socket.as_os_str().to_owned();
    name.push(".lock");
    let path = PathBuf::from(name);
    let failed = |source| SocketError::Bind {
        path: path.clone(),
        source,
    };
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(SOCKET_MODE)
        .custom_flags(
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                .bits()
                .cast_signed(),
        )
        .open(&path)
        .map_err(failed)?;
    let metadata = file.metadata().map_err(failed)?;
    if !metadata.is_file() || metadata.uid() != own_uid() || metadata.nlink() != 1 {
        return Err(failed(io::Error::from(ErrorKind::PermissionDenied)));
    }
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(SocketError::InUse(socket.to_owned())),
        Err(TryLockError::Error(source)) => Err(failed(source)),
    }
}

/// Takes the history writer's lock in canonical `data` without waiting.
///
/// # Errors
///
/// Returns an error if the lock file is untrusted, inaccessible or already held.
pub(crate) fn lock_data(data: &Path) -> Result<File, SocketError> {
    let failed = |source| SocketError::DataLock {
        path: data.to_owned(),
        source,
    };
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(SOCKET_MODE)
        .custom_flags(
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                .bits()
                .cast_signed(),
        )
        .open(data.join("daemon.lock"))
        .map_err(failed)?;
    let metadata = file.metadata().map_err(failed)?;
    if !metadata.is_file() || metadata.uid() != own_uid() || metadata.nlink() != 1 {
        return Err(failed(io::Error::from(ErrorKind::PermissionDenied)));
    }
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(SocketError::DataInUse(data.to_owned())),
        Err(TryLockError::Error(source)) => Err(failed(source)),
    }
}

/// Listens on `path` after acquiring its instance `lock`.
///
/// # Errors
///
/// A live or occupied path or an error binding or protecting the socket.
pub(crate) fn listen_locked(path: &Path, lock: File) -> Result<Listening, SocketError> {
    clear_stale(path)?;
    let bind_error = |source| SocketError::Bind {
        path: path.to_owned(),
        source,
    };
    let listener = UnixListener::bind(path).map_err(bind_error)?;
    fs::set_permissions(path, Permissions::from_mode(SOCKET_MODE)).map_err(bind_error)?;
    Ok(Listening { listener, lock })
}

/// Creates `directory` with mode 0700, or checks that the one there belongs
/// to this user and makes it 0700.
fn prepare_directory(directory: &Path) -> Result<(), SocketError> {
    let failed = |source| SocketError::Directory {
        path: directory.to_owned(),
        source,
    };
    let metadata = match fs::symlink_metadata(directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            DirBuilder::new()
                .recursive(true)
                .mode(DIRECTORY_MODE)
                .create(directory)
                .map_err(failed)?;
            fs::symlink_metadata(directory).map_err(failed)?
        }
        Err(error) => return Err(failed(error)),
    };
    // A symlink reads as not a directory here, so it can't redirect the
    // socket somewhere else.
    if !metadata.is_dir() || metadata.uid() != own_uid() {
        return Err(SocketError::Untrusted(directory.to_owned()));
    }
    if metadata.mode() & 0o777 != DIRECTORY_MODE {
        fs::set_permissions(directory, Permissions::from_mode(DIRECTORY_MODE)).map_err(failed)?;
    }
    Ok(())
}

/// Removes a socket nobody answers on. A socket somebody answers on means
/// another daemon runs.
fn clear_stale(path: &Path) -> Result<(), SocketError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(SocketError::Bind {
                path: path.to_owned(),
                source,
            });
        }
    };
    if !metadata.file_type().is_socket() {
        return Err(SocketError::Occupied(path.to_owned()));
    }
    if std::os::unix::net::UnixStream::connect(path).is_ok() {
        return Err(SocketError::InUse(path.to_owned()));
    }
    tracing::info!(socket = %path.display(), "removing the socket a previous daemon left behind");
    fs::remove_file(path).map_err(|source| SocketError::Bind {
        path: path.to_owned(),
        source,
    })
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

    use super::{SocketError, admits, is_same_user, listen, own_uid};

    #[tokio::test]
    async fn the_socket_directory_is_made_private_to_the_user() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("concierge");
        let socket = directory.join("daemon.sock");

        let _listener = listen(&socket).unwrap();

        assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(&socket).unwrap().mode() & 0o777, 0o600);
    }

    #[tokio::test]
    async fn an_open_directory_is_closed_down_before_the_socket_goes_in() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("concierge");
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, Permissions::from_mode(0o755)).unwrap();

        let _listener = listen(&directory.join("daemon.sock")).unwrap();

        assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
    }

    #[tokio::test]
    async fn a_symlinked_directory_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = root.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        let directory = root.path().join("concierge");
        std::os::unix::fs::symlink(&elsewhere, &directory).unwrap();

        let error = listen(&directory.join("daemon.sock")).unwrap_err();

        assert!(matches!(error, SocketError::Untrusted(_)), "{error:?}");
    }

    #[tokio::test]
    async fn a_stale_socket_is_replaced_and_a_live_one_is_not() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("concierge").join("daemon.sock");

        let first = listen(&socket).unwrap();
        let error = listen(&socket).unwrap_err();
        assert!(matches!(error, SocketError::InUse(_)), "{error:?}");

        drop(first);
        let _second = listen(&socket).unwrap();
    }

    #[tokio::test]
    async fn a_second_daemon_is_refused_while_the_first_holds_the_lock_without_an_answering_socket()
    {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("concierge").join("daemon.sock");
        let first = listen(&socket).unwrap();
        // As if the first hadn't bound yet: nothing answers on the path.
        fs::remove_file(&socket).unwrap();

        let error = listen(&socket).unwrap_err();

        assert!(matches!(error, SocketError::InUse(_)), "{error:?}");
        drop(first);
    }

    #[test]
    fn only_a_client_running_as_the_daemons_user_is_admitted() {
        assert!(admits(Ok(501), 501));
        assert!(!admits(Ok(0), 501));
        assert!(!admits(Ok(502), 501));
        assert!(!admits(Err(std::io::Error::other("no credentials")), 501));
    }

    #[tokio::test]
    async fn a_client_of_the_same_user_is_admitted_and_its_process_known() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("concierge").join("daemon.sock");
        let listening = listen(&socket).unwrap();

        let _client = UnixStream::connect(&socket).await.unwrap();
        let (accepted, _) = listening.listener.accept().await.unwrap();

        assert!(is_same_user(&accepted));
        let credentials = accepted.peer_cred().unwrap();
        assert_eq!(credentials.uid(), own_uid());
        // The Computer use checks trace the client by its process id.
        assert_eq!(
            credentials.pid(),
            Some(i32::try_from(std::process::id()).unwrap())
        );
    }

    #[tokio::test]
    async fn a_file_in_the_sockets_place_is_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("concierge").join("daemon.sock");
        fs::create_dir(socket.parent().unwrap()).unwrap();
        fs::write(&socket, "keep me").unwrap();

        let error = listen(&socket).unwrap_err();

        assert!(matches!(error, SocketError::Occupied(_)), "{error:?}");
        assert_eq!(fs::read_to_string(&socket).unwrap(), "keep me");
    }
}
