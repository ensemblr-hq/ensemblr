//! What can go wrong talking to the daemon.

use std::io;
use std::path::PathBuf;

use ensemblr_protocol::frame::FrameError;
use ensemblr_protocol::start::StartRefusal;
use ensemblr_protocol::{Failure, PROTOCOL_VERSION};

/// A call to the daemon that failed.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// Nothing answers on the socket: the daemon isn't running.
    #[error("the Ensemblr daemon isn't running: nothing answers at {}", socket.display())]
    Unreachable {
        /// The socket.
        socket: PathBuf,
        /// Why the connection failed.
        #[source]
        source: io::Error,
    },
    /// The daemon speaks another version of the protocol.
    #[error(
        "the Ensemblr daemon speaks protocol version {daemon} and this client {PROTOCOL_VERSION} \
         ({reason}); stop the daemon so the matching one starts"
    )]
    Incompatible {
        /// The version the daemon speaks.
        daemon: u32,
        /// The daemon's reason, a code word such as `protocol_mismatch`.
        reason: String,
    },
    /// Whatever answers on the socket didn't finish the handshake.
    #[error("the Ensemblr daemon didn't answer properly: {0}")]
    Handshake(String),
    /// The connection dropped while the call was in flight.
    #[error("lost the connection to the Ensemblr daemon")]
    Disconnected,
    /// A message couldn't be read or written.
    #[error(transparent)]
    Protocol(#[from] FrameError),
    /// The daemon refused the request.
    #[error(transparent)]
    Daemon(Failure),
    /// The daemon answered with something that doesn't fit the request.
    #[error("the Ensemblr daemon answered with something this client didn't expect")]
    Unexpected,
    /// The daemon couldn't be started.
    #[error("couldn't start {}", program.display())]
    Spawn {
        /// The daemon's program.
        program: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// macOS refused to start the app bundle's daemon agent.
    #[error("couldn't start the Ensemblr daemon through launchd: {reason}")]
    Launchd {
        /// What launchctl or Service Management said.
        reason: String,
    },
    /// The daemon this client started stopped before it answered.
    #[error(
        "the Ensemblr daemon stopped as it started{}; its log is {}",
        status.map(|status| format!(" (status {status})")).unwrap_or_default(),
        log.display()
    )]
    DaemonFailed {
        /// Its exit status; `None` when a signal ended it.
        status: Option<i32>,
        /// Where it logs.
        log: PathBuf,
    },
    /// The daemon this client started refused to start, and its exit
    /// status says why.
    #[error(
        "the Ensemblr daemon refused to start ({refusal:?}{}); its log is {}",
        place.as_ref().map(|place| format!(", {}", place.display())).unwrap_or_default(),
        log.display()
    )]
    DaemonRefused {
        /// Why.
        refusal: StartRefusal,
        /// The place it is about: the other channel's folder, or what sits
        /// where the socket goes.
        place: Option<PathBuf>,
        /// Where it logs.
        log: PathBuf,
    },
    /// The daemon this client started didn't answer in time.
    #[error(
        "the Ensemblr daemon didn't answer at {} after it was started; its log is {}",
        socket.display(),
        log.display()
    )]
    NotReady {
        /// The socket.
        socket: PathBuf,
        /// Where it logs.
        log: PathBuf,
    },
}

impl ClientError {
    /// Whether trying again later could work: the daemon wasn't there, or
    /// the connection dropped. A refusal or a version mismatch won't go
    /// away by waiting.
    #[must_use]
    pub const fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Unreachable { .. } | Self::Handshake(_) | Self::Disconnected | Self::Protocol(_)
        )
    }
}
