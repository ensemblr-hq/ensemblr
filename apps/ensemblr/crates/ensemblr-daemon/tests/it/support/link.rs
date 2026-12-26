//! A route to a daemon's socket through an in-memory pipe, as an SSH stream
//! would carry it.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use ensemblr_client::{Dial, DialError, Dialing, Reader, Writer};
use tokio::net::UnixStream;
use tokio::task::AbortHandle;

/// A route to a daemon's socket that a test can cut: bytes go through an
/// in-memory pipe, the open connections end, and while it is down every
/// dial fails.
pub(crate) struct Link {
    socket: PathBuf,
    down: AtomicBool,
    taps: Mutex<Vec<AbortHandle>>,
}

impl Link {
    /// A route to `socket`, up.
    pub(crate) fn new(socket: &Path) -> Self {
        Self {
            socket: socket.to_owned(),
            down: AtomicBool::new(false),
            taps: Mutex::default(),
        }
    }

    /// Ends every open connection and refuses new ones.
    pub(crate) fn cut(&self) {
        self.down.store(true, Ordering::SeqCst);
        for tap in self
            .taps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
        {
            tap.abort();
        }
    }

    /// Lets the client dial again.
    pub(crate) fn heal(&self) {
        self.down.store(false, Ordering::SeqCst);
    }
}

impl Dial for Link {
    /// Opens the socket behind an in-memory pipe and returns the client's two
    /// halves; refused while the route is down.
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            let refused = |source| DialError::Socket {
                socket: self.socket.clone(),
                source,
            };
            if self.down.load(Ordering::SeqCst) {
                return Err(refused(io::ErrorKind::ConnectionRefused.into()));
            }
            let stream = UnixStream::connect(&self.socket).await.map_err(refused)?;
            let (mut socket_in, mut socket_out) = stream.into_split();
            let (near, far) = tokio::io::duplex(64 * 1024);
            let (mut far_in, mut far_out) = tokio::io::split(far);
            let up = tokio::spawn(async move {
                let _copied = tokio::io::copy(&mut far_in, &mut socket_out).await;
            });
            let down = tokio::spawn(async move {
                let _copied = tokio::io::copy(&mut socket_in, &mut far_out).await;
            });
            self.taps
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend([up.abort_handle(), down.abort_handle()]);
            let (reader, writer) = tokio::io::split(near);
            Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
        })
    }

    /// The route's name in errors and logs.
    fn describe(&self) -> String {
        format!("test route to {}", self.socket.display())
    }
}
