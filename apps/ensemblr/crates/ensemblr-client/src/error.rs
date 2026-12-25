//! What can go wrong talking to the daemon.

use std::io;
use std::path::PathBuf;

use ensemblr_protocol::frame::FrameError;
use ensemblr_protocol::start::StartRefusal;
use ensemblr_protocol::{Failure, PROTOCOL_VERSION, TunnelFailure};

use crate::dial::DialError;

/// A call to the daemon that failed.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// A developer client was given protected local state.
    #[error(transparent)]
    LocalPlaces(#[from] ensemblr_core::paths::PlacesError),
    /// A developer client was given the installed app's keyring service.
    #[error(transparent)]
    LocalKeyring(#[from] ensemblr_core::product::InstalledKeyring),

    /// Nothing answers on the socket: the daemon isn't running.
    #[error("the Ensemblr daemon isn't running: nothing answers at {}", socket.display())]
    Unreachable {
        /// The socket.
        socket: PathBuf,
        /// Why the connection failed.
        #[source]
        source: io::Error,
    },
    /// The route to another Machine failed before any daemon answered.
    #[error(transparent)]
    Unroutable(#[from] DialError),
    /// The daemon speaks another version of the protocol.
    #[error(
        "the Ensemblr daemon speaks protocol version {daemon} and this client {PROTOCOL_VERSION} \
         ({reason}): {}",
        older_clause(*daemon)
    )]
    Incompatible {
        /// The version the daemon speaks.
        daemon: u32,
        /// The daemon's reason, a code word such as `protocol_mismatch`.
        reason: String,
    },
    /// The daemon turned this client away because an agent started it: its
    /// environment carries the daemon's agent mark (ADR 0237).
    #[error(
        "the Ensemblr daemon refused this connection: agents reach Ensemblr through its control \
         tools, not its socket"
    )]
    AgentProcess,
    /// Whatever answers on the socket didn't finish the handshake.
    #[error("the Ensemblr daemon didn't answer properly: {0}")]
    Handshake(String),
    /// The connection dropped while the call was in flight.
    #[error("lost the connection to the Ensemblr daemon")]
    Disconnected,
    /// A restart could not be queued on the daemon connection.
    #[error("the restart request could not be sent to the Ensemblr daemon")]
    NotSent,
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
    /// An unpacked daemon could not get a private extraction directory.
    #[error("couldn't prepare a private AppImage extraction under {}: {source}", path.display())]
    AppImageCache {
        /// The expected extraction parent.
        path: PathBuf,
        /// Why the extraction directory could not be prepared.
        #[source]
        source: io::Error,
    },
    /// The system's service manager, launchd or systemd, didn't bring the
    /// daemon up.
    #[error("couldn't start the Ensemblr daemon through its service manager: {reason}")]
    Service {
        /// What it said; for a systemd unit, with the unit and where it logs.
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
        match self {
            Self::Unreachable { .. }
            | Self::Handshake(_)
            | Self::Disconnected
            | Self::NotSent
            | Self::Protocol(_) => true,
            Self::Unroutable(error) => error.is_transient(),
            _ => false,
        }
    }

    /// For [`Self::Incompatible`] and a Fleet route that met another Fleet
    /// version, which side is older: versions only rise (ADR 0174), so the
    /// smaller one is. `None` for any other error, and for a daemon that
    /// rejected the same version.
    #[must_use]
    pub const fn older(&self) -> Option<Older> {
        match self {
            Self::Incompatible { daemon, .. } => Older::of(*daemon),
            // `ours` is the app's own daemon, which runs this app's build.
            Self::Unroutable(DialError::Fleet {
                failure: TunnelFailure::FleetVersion { ours, theirs },
                ..
            }) => {
                if *theirs < *ours {
                    Some(Older::Environment)
                } else if *theirs > *ours {
                    Some(Older::App)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

/// Which side of a protocol mismatch is older.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Older {
    /// The Environment's daemon: update Ensemblr there.
    Environment,
    /// This app or CLI: update it.
    App,
}

impl Older {
    /// The older side when the daemon speaks protocol version `daemon` and
    /// this client [`PROTOCOL_VERSION`].
    #[must_use]
    pub const fn of(daemon: u32) -> Option<Self> {
        if daemon < PROTOCOL_VERSION {
            Some(Self::Environment)
        } else if daemon > PROTOCOL_VERSION {
            Some(Self::App)
        } else {
            None
        }
    }
}

/// The end of [`ClientError::Incompatible`]'s message.
fn older_clause(daemon: u32) -> &'static str {
    match Older::of(daemon) {
        Some(Older::Environment) => "the daemon is older",
        Some(Older::App) => "this client is older",
        None => "the versions agree, so the daemon refused for another reason",
    }
}
