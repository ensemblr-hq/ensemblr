//! The socket clients connect to, in a directory only the user can enter.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{
    DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt as _, PermissionsExt,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::net::{AddressFamily, SocketAddrUnix, SocketType, connect, socket};

use tokio::net::{UnixListener, UnixStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::sleep;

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
    #[error("another daemon is already running on {}", .0.display())]
    InUse(PathBuf),
    /// Another socket's daemon already owns this history store.
    #[error("another daemon is using the data directory {}", .0.display())]
    DataInUse(PathBuf),
    /// The data lock could not be opened or taken.
    #[error("couldn't lock the data directory {}", path.display())]
    DataLock {
        /// The data directory.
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

/// Returns the uid used for local admission and ownership checks.
#[must_use]
pub fn own_uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// The exclusive instance lock, released once even with inherited descriptors.
#[derive(Debug)]
struct Lock(File);
impl Drop for Lock {
    /// Releases the open file description before closing the descriptor.
    fn drop(&mut self) {
        if let Err(error) = rustix::fs::flock(&self.0, rustix::fs::FlockOperation::Unlock) {
            tracing::warn!(%error, "couldn't release the daemon lock");
        }
    }
}

/// A shared claim on one socket path, retained through daemon shutdown.
#[derive(Clone, Debug)]
pub struct SocketLock(std::sync::Arc<LockedPath>);
#[derive(Debug)]
struct LockedPath {
    path: PathBuf,
    bound: std::sync::atomic::AtomicBool,
    _lock: Lock,
}

/// The data directory's exclusive writer claim.
#[derive(Debug)]
pub struct DataLock {
    _lock: Lock,
}

/// How long [`Listening::accept_until`] waits after a failed accept.
const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);

/// A listener that removes only its own socket before releasing its claim.
#[derive(Debug)]
pub struct Listening {
    listener: UnixListener,
    identity: (u64, u64),
    lock: SocketLock,
}

impl SocketLock {
    /// Secures the parent of `socket` and takes its sibling lock.
    /// # Errors
    /// Returns a setup error or contention without changing the socket.
    pub fn take(socket: &Path) -> Result<Self, SocketError> {
        let parent = socket
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| SocketError::NoDirectory(socket.to_owned()))?;
        prepare_socket_directory(parent)?;
        let mut name = socket.as_os_str().to_owned();
        name.push(".lock");
        let lock = lock_file(Path::new(&name)).map_err(|source| {
            if source.kind() == ErrorKind::WouldBlock {
                SocketError::InUse(socket.to_owned())
            } else {
                SocketError::Bind {
                    path: socket.to_owned(),
                    source,
                }
            }
        })?;
        Ok(Self(std::sync::Arc::new(LockedPath {
            path: socket.to_owned(),
            bound: false.into(),
            _lock: lock,
        })))
    }

    /// Binds the claimed path once on the current Tokio runtime.
    /// # Errors
    /// Returns an occupied, live or inaccessible socket error.
    pub fn bind(self) -> Result<Listening, SocketError> {
        let path = &self.0.path;
        if self.0.bound.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return Err(SocketError::InUse(path.clone()));
        }
        clear_stale(path)?;
        let failed = |source| SocketError::Bind {
            path: path.clone(),
            source,
        };
        let listener = UnixListener::bind(path).map_err(failed)?;
        let metadata = fs::symlink_metadata(path).map_err(failed)?;
        let identity = (metadata.dev(), metadata.ino());
        let listening = Listening {
            listener,
            identity,
            lock: self,
        };
        fs::set_permissions(&listening.lock.0.path, Permissions::from_mode(SOCKET_MODE)).map_err(
            |source| SocketError::Bind {
                path: listening.lock.0.path.clone(),
                source,
            },
        )?;
        Ok(listening)
    }
}
impl DataLock {
    /// Locks daemon.lock inside prepared `data` without waiting.
    /// # Errors
    /// Returns a data lock error for contention, untrusted files or I/O.
    pub fn take(data: &Path) -> Result<Self, SocketError> {
        lock_file(&data.join("daemon.lock"))
            .map(|lock| Self { _lock: lock })
            .map_err(|source| {
                if source.kind() == ErrorKind::WouldBlock {
                    SocketError::DataInUse(data.to_owned())
                } else {
                    SocketError::DataLock {
                        path: data.to_owned(),
                        source,
                    }
                }
            })
    }
}
impl Listening {
    /// Accepts the next same-user stream and its kernel PID, when available.
    /// # Errors
    /// Returns the listener's accept error; unreadable or foreign peers are skipped.
    pub async fn accept(&self) -> io::Result<(UnixStream, Option<i32>)> {
        loop {
            let (stream, _) = self.listener.accept().await?;
            if let Ok(credentials) = stream.peer_cred()
                && credentials.uid() == own_uid()
            {
                let pid = credentials.pid();
                return Ok((stream, pid));
            }
        }
    }

    /// Serves every stream accepted until `stopping` changes, then closes the
    /// listener and waits for the connections to end.
    ///
    /// `serve` makes one connection's task from its stream and the peer's
    /// process id. A failed accept, as when descriptors run out, is logged as
    /// `couldn't accept a {kind}` and retried after [`ACCEPT_BACKOFF`].
    pub async fn accept_until<F>(
        self,
        mut stopping: watch::Receiver<bool>,
        kind: &str,
        mut serve: impl FnMut(UnixStream, Option<i32>) -> F,
    ) where
        F: Future<Output = ()> + Send + 'static,
    {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                accepted = self.accept() => match accepted {
                    Ok((stream, pid)) => {
                        connections.spawn(serve(stream, pid));
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't accept a {kind}");
                        sleep(ACCEPT_BACKOFF).await;
                    }
                },
                Some(_) = connections.join_next(), if !connections.is_empty() => {}
                _ = stopping.changed() => break,
            }
        }
        drop(self);
        while connections.join_next().await.is_some() {}
    }
}
impl Drop for Listening {
    /// Removes only the inode bound under this claim, which is still held. The
    /// fields then drop in order, so the listener closes before the claim is released.
    fn drop(&mut self) {
        let path = &self.lock.0.path;
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return,
            Err(error) => {
                tracing::warn!(%error, socket = %path.display(), "couldn't inspect socket during close");
                return;
            }
        };
        if metadata.file_type().is_socket()
            && (metadata.dev(), metadata.ino()) == self.identity
            && let Err(error) = fs::remove_file(path)
        {
            tracing::warn!(%error, socket = %path.display(), "couldn't remove socket");
        }
    }
}

/// Opens and locks trusted `path`, returning a guard without truncating it.
fn lock_file(path: &Path) -> io::Result<Lock> {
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
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.uid() != own_uid() || metadata.nlink() != 1 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    file.set_permissions(Permissions::from_mode(SOCKET_MODE))?;
    rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
    Ok(Lock(file))
}

/// Creates `directory` with mode 0700, or checks that the one there belongs
/// to this user and makes it 0700.
/// # Errors
/// Returns an error for an untrusted, inaccessible or unprotectable directory.
pub fn prepare_socket_directory(directory: &Path) -> Result<(), SocketError> {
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
    if !metadata.is_dir() || metadata.uid() != own_uid() {
        return Err(SocketError::Untrusted(directory.to_owned()));
    }
    if metadata.mode() & 0o777 != DIRECTORY_MODE {
        fs::set_permissions(directory, Permissions::from_mode(DIRECTORY_MODE)).map_err(failed)?;
    }
    Ok(())
}

/// Returns the error for a system call on `path` that failed while binding.
fn bind_failed(path: &Path) -> impl Fn(io::Error) -> SocketError + Copy + '_ {
    |source| SocketError::Bind {
        path: path.to_owned(),
        source,
    }
}

/// Succeeds only when a nonblocking stream probe and a datagram probe of the
/// socket at `path` are both refused. Fails with [`SocketError::InUse`] when
/// either connects, and with the probe's error otherwise.
fn probe_refused(path: &Path) -> Result<(), SocketError> {
    let failed = bind_failed(path);
    let probe = socket(AddressFamily::UNIX, SocketType::STREAM, None)
        .map_err(|error| failed(error.into()))?;
    rustix::fs::fcntl_setfl(&probe, rustix::fs::OFlags::NONBLOCK)
        .map_err(|error| failed(error.into()))?;
    rustix::io::fcntl_setfd(&probe, rustix::io::FdFlags::CLOEXEC)
        .map_err(|error| failed(error.into()))?;
    let address = SocketAddrUnix::new(path).map_err(|error| failed(error.into()))?;
    match connect(&probe, &address) {
        Err(error) if error == rustix::io::Errno::CONNREFUSED => {}
        Ok(()) => return Err(SocketError::InUse(path.to_owned())),
        Err(error) => return Err(failed(error.into())),
    }
    let datagram = std::os::unix::net::UnixDatagram::unbound().map_err(failed)?;
    datagram.set_nonblocking(true).map_err(failed)?;
    match datagram.connect(path) {
        Err(error) if error.kind() == ErrorKind::ConnectionRefused => {}
        Ok(()) => return Err(SocketError::InUse(path.to_owned())),
        Err(error) => return Err(failed(error)),
    }
    Ok(())
}

/// Removes `path` only when nonblocking stream and datagram probes both refuse it.
/// A live macOS listener can refuse streams when its backlog is full; its socket
/// type still rejects datagrams independently of that backlog. Any ambiguity or
/// changed inode returns an error without removing the path.
fn clear_stale(path: &Path) -> Result<(), SocketError> {
    let failed = bind_failed(path);
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(failed(error)),
    };
    if !metadata.file_type().is_socket() {
        return Err(SocketError::Occupied(path.to_owned()));
    }
    probe_refused(path)?;
    let current = fs::symlink_metadata(path).map_err(failed)?;
    if !current.file_type().is_socket()
        || (current.dev(), current.ino()) != (metadata.dev(), metadata.ino())
    {
        return Err(SocketError::Occupied(path.to_owned()));
    }
    fs::remove_file(path).map_err(failed)
}

#[cfg(test)]
mod tests;
