//! How a [`crate::Client`] reaches one daemon (ADR 0193).
//!
//! A [`Dial`] opens a fresh connection each time it is called, and a client
//! calls it again whenever its connection drops. The connection is a pair of
//! halves, so any route fits: the daemon's Unix socket ([`SocketDial`]), the
//! stdin and stdout of an `ssh` child running `ensemblr daemon pipe` on
//! another Machine ([`SshDial`]), and later the Fleet's encrypted stream. The
//! handshake and everything after it are the same on each.

mod control;
mod fallback;
mod fleet;
mod ssh;

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use ensemblr_core::product::Channel;
pub use ensemblr_protocol::TunnelFailure;
pub use ensemblr_protocol::pipe::PipeFailure;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::UnixStream;

pub use control::ssh_control_dir;
pub use fallback::FallbackDial;
pub use fleet::FleetDial;
pub use ssh::{Askpass, SshDial, SshTarget, WebHost, web_host};

/// The read half of one connection to a daemon, before its handshake.
pub type Reader = Box<dyn AsyncRead + Send + Unpin>;

/// The write half of one connection to a daemon, before its handshake.
pub type Writer = Box<dyn AsyncWrite + Send + Unpin>;

/// What [`Dial::dial`] returns: the two halves of a new connection.
pub type Dialing<'a> =
    Pin<Box<dyn Future<Output = Result<(Reader, Writer), DialError>> + Send + 'a>>;

/// A way to reach one daemon, which a client calls again each time its
/// connection drops.
pub trait Dial: Send + Sync + 'static {
    /// Opens a fresh connection.
    fn dial(&self) -> Dialing<'_>;

    /// What it reaches, for errors and logs: a socket's path,
    /// `ssh://user@host`.
    fn describe(&self) -> String;

    /// Whether the daemon can go silent without its connection closing: it
    /// runs on another Machine, which may fall asleep. A client then asks it
    /// for a sign of life while nothing arrives.
    fn can_go_silent(&self) -> bool {
        true
    }
}

/// The daemon's Unix socket on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketDial {
    /// The socket.
    pub socket: PathBuf,
}

impl Dial for SocketDial {
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            let stream =
                UnixStream::connect(&self.socket)
                    .await
                    .map_err(|source| DialError::Socket {
                        socket: self.socket.clone(),
                        source,
                    })?;
            let (reader, writer) = stream.into_split();
            Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
        })
    }

    fn describe(&self) -> String {
        self.socket.display().to_string()
    }

    /// This Machine's daemon sleeps and wakes with its client.
    fn can_go_silent(&self) -> bool {
        false
    }
}

/// Why a dial failed, before any daemon answered.
#[derive(Debug, thiserror::Error)]
pub enum DialError {
    /// Nothing answers on the socket.
    #[error("nothing answers at {}", socket.display())]
    Socket {
        /// The socket.
        socket: PathBuf,
        /// Why the connection failed.
        #[source]
        source: std::io::Error,
    },
    /// `ssh` couldn't log in or run the command; `stderr` is its last lines,
    /// as it wrote them.
    #[error("ssh to {target} failed{}: {stderr}", status.map(|status| format!(" (status {status})")).unwrap_or_default())]
    Ssh {
        /// What it reached for.
        target: String,
        /// Its exit status; `None` when a signal ended it or it didn't
        /// start.
        status: Option<i32>,
        /// Its last lines of standard error.
        stderr: String,
    },
    /// The other Machine's `ensemblr daemon pipe` said its daemon can't
    /// start.
    #[error("{target}: {failure}")]
    Pipe {
        /// What it reached for.
        target: String,
        /// What that Machine saw.
        failure: PipeFailure,
    },
    /// The other Machine runs the CLI of another Channel.
    #[error("{target} runs Ensemblr's {theirs} channel, this app is {ours}")]
    Channel {
        /// What it reached for.
        target: String,
        /// The other Machine's Channel.
        theirs: Channel,
        /// This app's.
        ours: Channel,
    },
    /// Its `ensemblr` has no `daemon pipe`: it is older than this app.
    #[error("{target}'s Ensemblr is older than this app: it has no `daemon pipe`")]
    NoPipe {
        /// What it reached for.
        target: String,
    },
    /// The Fleet route failed (ADR 0195); `failure` says how.
    #[error("{target} over the Fleet: {failure}")]
    Fleet {
        /// What it reached for.
        target: String,
        /// What the tunnel answered.
        failure: TunnelFailure,
    },
}

impl DialError {
    /// Whether trying again later could work: the network or the login
    /// failed, the daemon over there didn't start, or nothing answered on
    /// the Fleet's TCP port. Another Channel, an Ensemblr with no
    /// `daemon pipe`, a Machine the Fleet doesn't admit or another Fleet
    /// version won't change by waiting.
    #[must_use]
    pub const fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Socket { .. }
                | Self::Ssh { .. }
                | Self::Pipe { .. }
                | Self::Fleet {
                    failure: TunnelFailure::Unreachable { .. } | TunnelFailure::Timeout,
                    ..
                }
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use ensemblr_protocol::frame::{read_message, write_message};
    use ensemblr_protocol::handshake::{Hello, HelloReply};
    use ensemblr_protocol::{PROTOCOL_VERSION, Request, Response};
    use tokio::io::{DuplexStream, ReadHalf, WriteHalf, split};
    use tokio::time::timeout;

    use super::{
        Dial, DialError, Dialing, FallbackDial, Reader, SocketDial, TunnelFailure, Writer,
    };
    use crate::client::Client;
    use crate::error::{ClientError, Older};

    /// A route that hands out the client's half of one `duplex` pair per
    /// dial: the far halves go to `daemons`.
    struct Duplex {
        daemons: tokio::sync::mpsc::UnboundedSender<DuplexStream>,
    }

    impl Dial for Duplex {
        fn dial(&self) -> Dialing<'_> {
            Box::pin(async move {
                let (near, far) = tokio::io::duplex(64 * 1024);
                self.daemons.send(far).unwrap();
                let (reader, writer): (ReadHalf<DuplexStream>, WriteHalf<DuplexStream>) =
                    split(near);
                Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
            })
        }

        fn describe(&self) -> String {
            "duplex".to_owned()
        }
    }

    /// A daemon on `stream`: it welcomes the hello and answers every
    /// request with `Done`.
    async fn daemon(mut stream: DuplexStream, welcome: HelloReply) {
        let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
        write_message(&mut stream, &welcome).await.unwrap();
        while let Some(frame) = read_message::<ensemblr_protocol::ClientFrame, _>(&mut stream)
            .await
            .unwrap_or(None)
        {
            let answer = ensemblr_protocol::ServerFrame::Response {
                id: frame.id,
                outcome: ensemblr_protocol::Outcome::Ok(Response::Done),
            };
            if write_message(&mut stream, &answer).await.is_err() {
                return;
            }
        }
    }

    /// The reply of a daemon that speaks this client's protocol.
    fn welcome() -> HelloReply {
        HelloReply::Welcome {
            protocol: PROTOCOL_VERSION,
            daemon: "1.2.3".to_owned(),
        }
    }

    #[tokio::test]
    async fn a_client_runs_over_any_pair_of_halves() {
        let (daemons, mut incoming) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(stream) = incoming.recv().await {
                tokio::spawn(daemon(stream, welcome()));
            }
        });

        let client = Client::dial(Arc::new(Duplex { daemons }), "test")
            .await
            .unwrap();

        assert_eq!(client.daemon_version().await.unwrap(), "1.2.3");
        client.done(Request::Stop).await.unwrap();
        assert_eq!(client.route(), "duplex");
        assert_eq!(client.socket(), None);
    }

    #[tokio::test]
    async fn a_dropped_connection_is_dialed_again() {
        let (daemons, mut incoming) = tokio::sync::mpsc::unbounded_channel();
        let client = {
            tokio::spawn(async move {
                // The first connection welcomes the client and hangs up.
                let mut first = incoming.recv().await.unwrap();
                let _hello: Option<Hello> = read_message(&mut first).await.unwrap();
                write_message(&mut first, &welcome()).await.unwrap();
                drop(first);
                while let Some(stream) = incoming.recv().await {
                    tokio::spawn(daemon(stream, welcome()));
                }
            });
            Client::dial(Arc::new(Duplex { daemons }), "test")
                .await
                .unwrap()
        };
        // Let the reader see the hang-up.
        client.connection().await.unwrap().ended().await;

        client.done(Request::Stop).await.unwrap();
    }

    /// Longer than a Machine that fell asleep still counts as connected
    /// (PS-527).
    const NOTICED: Duration = Duration::from_secs(45);

    /// A client of a Machine that falls asleep right after its welcome: it
    /// answers nothing more, and hangs up on nobody while the stream returned
    /// with the client lives.
    async fn asleep() -> (Client, DuplexStream) {
        let (daemons, mut incoming) = tokio::sync::mpsc::unbounded_channel();
        let dialing = Client::dial(Arc::new(Duplex { daemons }), "test");
        let falling_asleep = async {
            let mut stream = incoming.recv().await.unwrap();
            let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
            write_message(&mut stream, &welcome()).await.unwrap();
            stream
        };
        let (client, stream) = tokio::join!(dialing, falling_asleep);
        (client.unwrap(), stream)
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_connection_to_a_machine_that_fell_asleep_ends() {
        let (client, _stream) = asleep().await;
        let connection = client.connection().await.unwrap();

        assert!(timeout(NOTICED, connection.ended()).await.is_ok());

        assert!(connection.is_closed());
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_to_a_machine_that_fell_asleep_stops_waiting() {
        let (client, _stream) = asleep().await;

        let answer = timeout(NOTICED, client.done(Request::Stop)).await;

        assert!(
            matches!(answer, Ok(Err(ClientError::Disconnected))),
            "{answer:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_machine_that_is_awake_stays_connected_while_nothing_happens() {
        let (daemons, mut incoming) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(stream) = incoming.recv().await {
                tokio::spawn(daemon(stream, welcome()));
            }
        });
        let client = Client::dial(Arc::new(Duplex { daemons }), "test")
            .await
            .unwrap();
        let connection = client.connection().await.unwrap();

        tokio::time::sleep(NOTICED * 100).await;

        assert!(!connection.is_closed());
    }

    #[tokio::test]
    async fn nothing_on_the_socket_stays_unreachable_not_unroutable() {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("daemon.sock");

        let error = Client::dial(
            Arc::new(SocketDial {
                socket: socket.clone(),
            }),
            "test",
        )
        .await
        .unwrap_err();

        assert!(
            matches!(&error, ClientError::Unreachable { socket: found, .. } if *found == socket),
            "{error:?}"
        );
    }

    /// A route that never connects.
    struct Down;

    impl Dial for Down {
        fn dial(&self) -> Dialing<'_> {
            Box::pin(async {
                Err(DialError::Fleet {
                    target: "down".to_owned(),
                    failure: TunnelFailure::Timeout,
                })
            })
        }

        fn describe(&self) -> String {
            "down".to_owned()
        }
    }

    #[tokio::test]
    async fn a_route_that_cant_connect_gives_way_to_the_next() {
        let (daemons, mut incoming) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(stream) = incoming.recv().await {
                tokio::spawn(daemon(stream, welcome()));
            }
        });
        let route = FallbackDial {
            first: Arc::new(Down),
            then: Some(Arc::new(Duplex { daemons })),
        };

        let client = Client::dial(Arc::new(route), "test").await.unwrap();

        assert_eq!(client.daemon_version().await.unwrap(), "1.2.3");
        assert_eq!(client.route(), "down or duplex");
    }

    #[test]
    fn a_fleet_route_that_met_another_version_names_the_older_side() {
        let version = |ours, theirs| {
            ClientError::Unroutable(DialError::Fleet {
                target: "fleet://ravel".to_owned(),
                failure: TunnelFailure::FleetVersion { ours, theirs },
            })
        };

        assert_eq!(version(1, 2).older(), Some(Older::App));
        assert_eq!(version(2, 1).older(), Some(Older::Environment));
        assert_eq!(version(1, 1).older(), None);
        assert_eq!(
            version(1, 2).to_string(),
            "fleet://ravel over the Fleet: the other side speaks Fleet version 2, this one 1"
        );
    }

    #[test]
    fn only_a_fleet_route_that_could_answer_later_is_transient() {
        let fleet = |failure| DialError::Fleet {
            target: "fleet://ravel".to_owned(),
            failure,
        };

        assert!(fleet(TunnelFailure::Timeout).is_transient());
        assert!(fleet(TunnelFailure::Unreachable { tried: Vec::new() }).is_transient());
        assert!(!fleet(TunnelFailure::NotAdmitted).is_transient());
        assert!(!fleet(TunnelFailure::NotJoined).is_transient());
        assert!(!fleet(TunnelFailure::FleetVersion { ours: 1, theirs: 2 }).is_transient());
    }

    #[test]
    fn only_a_dial_that_could_work_later_is_transient() {
        let ssh = DialError::Ssh {
            target: "ssh://u@h".to_owned(),
            status: Some(255),
            stderr: "Connection refused".to_owned(),
        };
        let no_pipe = DialError::NoPipe {
            target: "ssh://u@h".to_owned(),
        };

        assert!(ssh.is_transient());
        assert!(!no_pipe.is_transient());
        assert_eq!(
            ssh.to_string(),
            "ssh to ssh://u@h failed (status 255): Connection refused"
        );
    }
}
