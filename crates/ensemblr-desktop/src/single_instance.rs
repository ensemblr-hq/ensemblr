//! One app per user (ADR 0105), over a Unix socket on both platforms
//! (Concierge's `control/socket.rs`, generalised over the line).
//!
//! The owner holds an exclusive lock on `app.lock` in a directory only the
//! user may reach and listens on `app.sock` beside it, mode 0600. The lock,
//! not the socket, says who owns: the system lets go of it however the
//! owner exits, so a socket a crashed app left behind is replaced, never
//! trusted. A second launch that finds the lock taken connects, writes one
//! line, and reads one line back: `ok`, or why the owner refused. The owner
//! gives a line two seconds and 1 MiB, so a client that stalls or floods it
//! is cut off.
//!
//! Phase 7, Builder C moves the mechanism here; Concierge keeps parsing its
//! own requests over it, and Ensemblr's line is `{"activate":"main"}`.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the owner keeps while it serves. Dropped, it stops listening,
/// removes its socket and lets go of the lock.
#[derive(Debug)]
pub struct Listening {
    socket: PathBuf,
}

impl Listening {
    /// The socket it listens on.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.socket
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

/// Takes the single instance in `directory`, or hands `forward` to the
/// owner, waiting up to `patience` for its answer. As the owner, `accept`
/// takes each second launch's line: `Ok` answers `ok`, `Err` answers its
/// words. Run it on a tokio runtime.
#[expect(clippy::unused_async, reason = "phase 7 step 0: Builder C implements")]
pub async fn claim(
    directory: &Path,
    forward: Option<&str>,
    patience: Duration,
    accept: impl Fn(String) -> Result<(), String> + Send + Sync + 'static,
) -> Claim {
    let _ = (forward, patience, accept);
    Claim::Alone(format!(
        "{}: phase 7 step 0 keeps no single instance",
        directory.display()
    ))
}
