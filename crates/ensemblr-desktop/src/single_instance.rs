//! One app per user (ADR 0105), over a Unix socket on both platforms
//! (Concierge's `control/socket.rs`, generalised over the line).
//!
//! The owner holds an exclusive lock on [`LOCK`] in a directory only the
//! user may reach and listens on [`SOCKET`] beside it, mode 0600. The lock,
//! not the socket, says who owns: the system lets go of it however the
//! owner exits, so a socket a crashed app left behind is replaced, never
//! trusted. A second launch that finds the lock taken connects, writes one
//! line, and reads one line back: `ok`, or why the owner refused. The owner
//! gives a line [`READ_PATIENCE`] and [`MAX_LINE_BYTES`], so a client that
//! stalls or floods it is cut off.
//!
//! What a line asks for is each app's: Concierge parses its own requests
//! over it, and Ensemblr's line is `{"activate":"main"}`. It is plain Unix,
//! so its tests run on Linux too.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWriteExt as _, BufReader,
};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

/// The socket the owner listens on.
pub const SOCKET: &str = "app.sock";

/// The file whose lock says who owns, beside the socket.
pub const LOCK: &str = "app.lock";

/// The longest line read, either way.
pub const MAX_LINE_BYTES: u64 = 1 << 20;

/// How long the owner waits for a line, and for it to take the answer.
pub const READ_PATIENCE: Duration = Duration::from_secs(2);

/// How often a second launch tries the socket again while the owner, which
/// took the lock a moment ago, isn't listening yet; and how long the owner
/// rests after a failed accept.
const RETRY_EVERY: Duration = Duration::from_millis(50);

/// The answer to a line the owner took.
const OK: &str = "ok";

/// What the owner does with a second launch's line.
type Accept = dyn Fn(String) -> Result<(), String> + Send + Sync;

/// What the owner keeps while it serves. Dropped, it stops listening,
/// removes its socket and lets go of the lock.
#[derive(Debug)]
pub struct Listening {
    serving: JoinHandle<()>,
    socket: PathBuf,
    /// Dropped after the socket is gone, so the next owner never finds it.
    _lock: File,
}

impl Listening {
    /// The socket it listens on.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.socket
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.serving.abort();
        if let Err(error) = fs::remove_file(&self.socket)
            && error.kind() != ErrorKind::NotFound
        {
            tracing::debug!(%error, socket = %self.socket.display(), "couldn't remove the app's socket");
        }
    }
}

/// Who this process turned out to be.
#[derive(Debug)]
pub enum Claim {
    /// The owner. It serves second launches until `Listening` is dropped,
    /// handing each one's line to the `accept` given to [`claim`].
    Owner(Listening),
    /// Another instance owns it and took the line.
    Forwarded,
    /// Another instance owns it but refused the line, saying why.
    Refused(String),
    /// The single instance can't be set up here, and why; the app runs
    /// anyway, and a second launch starts a second app.
    Alone(String),
}

/// Takes the single instance in `directory`, or hands `forward`, one line
/// with no line break in it, to the owner, waiting up to `patience` for its
/// answer; with nothing to forward it only finds the owner. As the owner,
/// `accept` takes each second launch's line: `Ok` answers `ok`, `Err`
/// answers its words. Run it on a tokio runtime.
pub async fn claim(
    directory: &Path,
    forward: Option<&str>,
    patience: Duration,
    accept: impl Fn(String) -> Result<(), String> + Send + Sync + 'static,
) -> Claim {
    if let Err(error) = DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
    {
        return Claim::Alone(format!("{} can't be made ({error})", directory.display()));
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(directory.join(LOCK));
    let lock = match lock {
        Ok(lock) => lock,
        Err(error) => {
            return Claim::Alone(format!("the app's lock file can't be opened ({error})"));
        }
    };
    match lock.try_lock() {
        Ok(()) => listen(&directory.join(SOCKET), lock, Arc::new(accept)),
        Err(TryLockError::WouldBlock) => {
            hand_over(&directory.join(SOCKET), forward, patience).await
        }
        Err(TryLockError::Error(error)) => {
            Claim::Alone(format!("the app's lock can't be taken ({error})"))
        }
    }
}

/// Listens on `socket`, holding `lock`. Whatever is at `socket` was left by
/// an owner that is gone: the lock is this process's now.
fn listen(socket: &Path, lock: File, accept: Arc<Accept>) -> Claim {
    match fs::remove_file(socket) {
        Ok(()) => tracing::debug!(socket = %socket.display(), "replaced a stale socket"),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Claim::Alone(format!("a stale socket can't be removed ({error})")),
    }
    let listener = match UnixListener::bind(socket) {
        Ok(listener) => listener,
        Err(error) => return Claim::Alone(format!("the app's socket can't be opened ({error})")),
    };
    if let Err(error) = fs::set_permissions(socket, Permissions::from_mode(0o600)) {
        let _removed = fs::remove_file(socket);
        return Claim::Alone(format!("the app's socket can't be kept private ({error})"));
    }
    Claim::Owner(Listening {
        serving: tokio::spawn(serve(listener, accept)),
        socket: socket.to_path_buf(),
        _lock: lock,
    })
}

/// Answers every second launch until [`Listening`] is dropped.
async fn serve(listener: UnixListener, accept: Arc<Accept>) {
    loop {
        match listener.accept().await {
            Ok((stream, _address)) => {
                tokio::spawn(answer(stream, Arc::clone(&accept)));
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't accept a launch on the app's socket");
                sleep(RETRY_EVERY).await;
            }
        }
    }
}

/// Reads one line from `stream`, hands it to `accept` and says how that
/// went.
async fn answer(mut stream: UnixStream, accept: Arc<Accept>) {
    let reply = match timeout(READ_PATIENCE, read_line(&mut stream)).await {
        Ok(Ok(line)) => match accept(line) {
            Ok(()) => OK.to_owned(),
            Err(reason) => reason,
        },
        Ok(Err(error)) => format!("the request couldn't be read ({error})"),
        Err(_late) => "the request took too long".to_owned(),
    };
    let reply = format!("{}\n", reply.replace(['\n', '\r'], " "));
    match timeout(READ_PATIENCE, stream.write_all(reply.as_bytes())).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::debug!(%error, "a launch went before its answer"),
        Err(_late) => tracing::debug!("a launch didn't take its answer"),
    }
}

/// Hands `forward` to the owner listening on `socket`.
async fn hand_over(socket: &Path, forward: Option<&str>, patience: Duration) -> Claim {
    let Some(forward) = forward else {
        return Claim::Forwarded;
    };
    let line = format!("{}\n", forward.trim_end_matches(['\n', '\r']));
    match timeout(patience, ask(socket, &line)).await {
        Ok(Ok(reply)) if reply == OK => Claim::Forwarded,
        Ok(Ok(reply)) if reply.is_empty() => Claim::Refused("it didn't answer".to_owned()),
        Ok(Ok(reply)) => Claim::Refused(reply),
        Ok(Err(error)) => Claim::Refused(error.to_string()),
        Err(_late) => Claim::Refused("it didn't answer".to_owned()),
    }
}

/// Writes `line` to the owner and reads its answer.
async fn ask(socket: &Path, line: &str) -> io::Result<String> {
    let mut stream = connect(socket).await?;
    stream.write_all(line.as_bytes()).await?;
    read_line(&mut stream).await
}

/// Connects to `socket`, trying again while nobody listens there yet: the
/// owner takes the lock a moment before it listens.
async fn connect(socket: &Path) -> io::Result<UnixStream> {
    loop {
        match UnixStream::connect(socket).await {
            Ok(stream) => return Ok(stream),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) =>
            {
                sleep(RETRY_EVERY).await;
            }
            Err(error) => return Err(error),
        }
    }
}

/// One line from `stream`, without its end, refused past
/// [`MAX_LINE_BYTES`] or when it isn't UTF-8. Empty when the other end
/// closed first.
async fn read_line(stream: impl AsyncRead + Unpin) -> io::Result<String> {
    let mut line = Vec::new();
    BufReader::new(stream.take(MAX_LINE_BYTES + 1))
        .read_until(b'\n', &mut line)
        .await?;
    if u64::try_from(line.len()).unwrap_or(u64::MAX) > MAX_LINE_BYTES {
        return Err(io::Error::new(ErrorKind::InvalidData, "it is too long"));
    }
    let line = String::from_utf8(line)
        .map_err(|_| io::Error::new(ErrorKind::InvalidData, "it isn't UTF-8"))?;
    Ok(line.trim_end_matches(['\n', '\r']).to_owned())
}

#[cfg(test)]
mod tests;
