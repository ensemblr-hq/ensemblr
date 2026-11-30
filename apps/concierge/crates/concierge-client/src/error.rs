//! What can go wrong talking to the daemon.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use concierge_protocol::frame::FrameError;
use concierge_protocol::{Failure, SocketPathError};

/// A call to the daemon that failed.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// There's no socket path to connect to.
    #[error(transparent)]
    NoSocket(#[from] SocketPathError),
    /// Nothing answers on the socket: the daemon isn't running.
    #[error("the Concierge daemon isn't running: nothing answers at {}", socket.display())]
    Unreachable {
        /// The socket.
        socket: PathBuf,
        /// Why the connection failed.
        #[source]
        source: io::Error,
    },
    /// The daemon speaks another version of the protocol.
    #[error("{reason}")]
    Incompatible {
        /// The version the daemon speaks.
        daemon: u32,
        /// The daemon's explanation.
        reason: String,
    },
    /// Whatever answers on the socket didn't finish the handshake.
    #[error("the Concierge daemon didn't answer properly: {0}")]
    Handshake(String),
    /// The connection dropped while the call was in flight.
    #[error("lost the connection to the Concierge daemon")]
    Disconnected,
    /// A restart could not be queued on the daemon connection.
    #[error("the restart request could not be sent to the Concierge daemon")]
    NotSent,
    /// The daemon kept the connection open but didn't answer in time. Not
    /// transient: it may still carry the request out, so sending it again
    /// could do it twice.
    #[error("the Concierge daemon didn't answer within {} seconds", after.as_secs())]
    TimedOut {
        /// How long the call waited.
        after: Duration,
    },
    /// A message couldn't be read or written.
    #[error(transparent)]
    Protocol(#[from] FrameError),
    /// The daemon refused the request.
    #[error(transparent)]
    Daemon(Failure),
    /// The daemon answered with something that doesn't fit the request.
    #[error("the Concierge daemon answered with something this client didn't expect")]
    Unexpected,
}

impl ClientError {
    /// Whether trying again later could work: the daemon wasn't there, or
    /// the connection dropped. A refusal or a version mismatch won't go
    /// away by waiting.
    #[must_use]
    pub const fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Unreachable { .. }
                | Self::Handshake(_)
                | Self::Disconnected
                | Self::NotSent
                | Self::Protocol(_)
        )
    }
}
