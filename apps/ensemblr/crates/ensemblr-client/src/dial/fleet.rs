//! The Fleet's route (ADR 0195): a member reached through the tunnel socket
//! of the app's own Environment. The app never holds the Machine's key; its
//! own daemon dials TCP, runs the Noise handshake and copies bytes both ways.

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use ensemblr_host::awake::unless_slept;
use ensemblr_protocol::{
    FleetMember, TUNNEL_LINE_MAX, TunnelAnswer, TunnelFailure, TunnelRequest, parse_tunnel_line,
    tunnel_line,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

use super::{Dial, DialError, Dialing, Reader, Writer};

/// How long the daemon may take to answer the request line. Its own
/// connect-and-handshake budget is 10 s (ADR 0195), so this only ends a
/// daemon that hangs.
const ANSWER_PATIENCE: Duration = Duration::from_secs(15);

/// Reaches `member` through `tunnel`, the `fleet.sock` of the app's own
/// Environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetDial {
    /// The tunnel socket.
    pub tunnel: PathBuf,
    /// The member to reach: its key, addresses, hostnames and port.
    pub member: FleetMember,
}

impl FleetDial {
    fn request(&self) -> TunnelRequest {
        let port = self.member.port;
        TunnelRequest::new(
            self.member.key,
            self.member
                .addresses
                .iter()
                .map(|address| SocketAddr::new(*address, port))
                .collect(),
            self.member
                .hostnames
                .iter()
                .map(|host| (host.clone(), port))
                .collect(),
        )
    }

    fn socket_error(&self, source: io::Error) -> DialError {
        DialError::Socket {
            socket: self.tunnel.clone(),
            source,
        }
    }

    async fn open(&self) -> Result<(Reader, Writer), DialError> {
        let mut stream = UnixStream::connect(&self.tunnel)
            .await
            .map_err(|source| self.socket_error(source))?;
        let line = tunnel_line(&self.request())
            .map_err(|source| self.socket_error(io::Error::other(source)))?;
        stream
            .write_all(&line)
            .await
            .map_err(|source| self.socket_error(source))?;
        match read_answer(&mut stream)
            .await
            .map_err(|source| self.socket_error(source))?
        {
            TunnelAnswer::Open { via } => {
                tracing::debug!(member = %self.member.name, %via, "fleet tunnel open");
                let (reader, writer) = stream.into_split();
                Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
            }
            TunnelAnswer::Failed { failure } => Err(DialError::Fleet {
                target: self.describe(),
                failure,
            }),
        }
    }
}

impl FleetDial {
    /// Opens the tunnel on the clock `slept`. Returns the two halves of the
    /// connection, or why there are none.
    ///
    /// # Remarks
    ///
    /// A try this Machine slept during is made again, whatever it came to:
    /// [`ANSWER_PATIENCE`] stood still and the daemon's connect is likely
    /// dead. It costs no prompt, unlike an SSH dial, and gives a Machine that
    /// would fall back to SSH the Fleet again (ADR 0334).
    async fn dial_by(
        &self,
        slept: impl Fn() -> Duration + Sync,
    ) -> Result<(Reader, Writer), DialError> {
        loop {
            let opening = tokio::time::timeout(ANSWER_PATIENCE, self.open());
            let Some(opened) = unless_slept(opening, &slept).await else {
                tracing::debug!(
                    member = %self.member.name,
                    "the Machine slept while dialing, starting over"
                );
                continue;
            };
            return opened.unwrap_or_else(|_elapsed| {
                Err(DialError::Fleet {
                    target: self.describe(),
                    failure: TunnelFailure::Timeout,
                })
            });
        }
    }
}

/// Reads the answer line one byte at a time: whatever follows it is the
/// member's, and a buffered reader would swallow it.
async fn read_answer(stream: &mut UnixStream) -> io::Result<TunnelAnswer> {
    let mut line = Vec::new();
    loop {
        let byte = stream.read_u8().await?;
        if byte == b'\n' {
            return parse_tunnel_line(&line).map_err(io::Error::other);
        }
        if line.len() >= TUNNEL_LINE_MAX {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the tunnel's answer is too long",
            ));
        }
        line.push(byte);
    }
}

impl Dial for FleetDial {
    /// Opens the tunnel on the real clock, `ensemblr_host::awake::slept`.
    /// Returns the two halves of the connection, or a `DialError` when the
    /// tunnel refuses, the socket fails or no answer comes within
    /// `ANSWER_PATIENCE` on a Machine that stayed awake.
    fn dial(&self) -> Dialing<'_> {
        Box::pin(self.dial_by(ensemblr_host::awake::slept))
    }

    fn describe(&self) -> String {
        format!("fleet://{}", self.member.name)
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::sync::atomic::{AtomicU64, Ordering};

    use ensemblr_core::EnvironmentId;
    use ensemblr_core::fleet::MachineKey;
    use tokio::io::AsyncBufReadExt;
    use tokio::net::UnixListener;
    use tokio::time::{Instant, sleep};

    use super::*;

    fn member() -> FleetMember {
        FleetMember {
            key: MachineKey([7; 32]),
            environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e"
                .parse::<EnvironmentId>()
                .unwrap(),
            name: "mac-mini".to_owned(),
            added_by: MachineKey([7; 32]),
            revision: 1,
            addresses: vec!["10.0.0.5".parse::<IpAddr>().unwrap()],
            hostnames: vec!["mini.local".to_owned()],
            port: 7733,
        }
    }

    fn dial_in(directory: &tempfile::TempDir) -> (FleetDial, UnixListener) {
        let tunnel = directory.path().join("fleet.sock");
        let listener = UnixListener::bind(&tunnel).unwrap();
        (
            FleetDial {
                tunnel,
                member: member(),
            },
            listener,
        )
    }

    #[tokio::test]
    async fn the_request_names_the_member_and_its_places() {
        let directory = tempfile::tempdir().unwrap();
        let (dial, listener) = dial_in(&directory);
        let daemon = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = tokio::io::BufReader::new(stream);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            let request: TunnelRequest = parse_tunnel_line(line.as_bytes()).unwrap();
            let answer = tunnel_line(&TunnelAnswer::Open {
                via: "10.0.0.5:7733".to_owned(),
            })
            .unwrap();
            stream.write_all(&answer).await.unwrap();
            request
        });

        dial.dial().await.unwrap();

        let request = daemon.await.unwrap();
        assert!(request.is_tunnel());
        assert_eq!(request.key, MachineKey([7; 32]));
        assert_eq!(request.addresses, vec!["10.0.0.5:7733".parse().unwrap()]);
        assert_eq!(request.hostnames, vec![("mini.local".to_owned(), 7733)]);
    }

    #[tokio::test]
    async fn bytes_after_the_answer_reach_the_connection_whole() {
        let directory = tempfile::tempdir().unwrap();
        let (dial, listener) = dial_in(&directory);
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut sink = [0_u8; 512];
            let _ = stream.read(&mut sink).await.unwrap();
            let mut bytes = tunnel_line(&TunnelAnswer::Open {
                via: "x".to_owned(),
            })
            .unwrap();
            bytes.extend_from_slice(b"hello");
            stream.write_all(&bytes).await.unwrap();
            stream.shutdown().await.unwrap();
        });

        let (mut reader, _writer) = dial.dial().await.unwrap();
        let mut received = Vec::new();
        reader.read_to_end(&mut received).await.unwrap();

        assert_eq!(received, b"hello");
    }

    #[tokio::test]
    async fn a_refused_tunnel_says_why() {
        let directory = tempfile::tempdir().unwrap();
        let (dial, listener) = dial_in(&directory);
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut sink = [0_u8; 512];
            let _ = stream.read(&mut sink).await.unwrap();
            let answer = tunnel_line(&TunnelAnswer::Failed {
                failure: TunnelFailure::NotAdmitted,
            })
            .unwrap();
            stream.write_all(&answer).await.unwrap();
        });

        let error = dial.dial().await.err().unwrap();

        assert!(
            matches!(
                &error,
                DialError::Fleet { failure: TunnelFailure::NotAdmitted, target }
                    if target == "fleet://mac-mini"
            ),
            "{error:?}"
        );
        assert!(!error.is_transient());
    }

    #[tokio::test]
    async fn no_tunnel_socket_is_a_socket_error() {
        let directory = tempfile::tempdir().unwrap();
        let dial = FleetDial {
            tunnel: directory.path().join("fleet.sock"),
            member: member(),
        };

        let error = dial.dial().await.err().unwrap();

        assert!(matches!(error, DialError::Socket { .. }), "{error:?}");
    }

    #[tokio::test]
    async fn a_garbled_answer_is_an_error_not_a_hang() {
        let directory = tempfile::tempdir().unwrap();
        let (dial, listener) = dial_in(&directory);
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut sink = [0_u8; 512];
            let _ = stream.read(&mut sink).await.unwrap();
            stream.write_all(b"not json\n").await.unwrap();
        });

        let error = dial.dial().await.err().unwrap();

        assert!(matches!(error, DialError::Socket { .. }), "{error:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_dial_a_sleep_fell_into_starts_over() {
        let directory = tempfile::tempdir().unwrap();
        let (dial, listener) = dial_in(&directory);
        tokio::spawn(async move {
            let (held, _) = listener.accept().await.unwrap();
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut sink = [0_u8; 512];
            let _ = stream.read(&mut sink).await.unwrap();
            let answer = tunnel_line(&TunnelAnswer::Open {
                via: "x".to_owned(),
            })
            .unwrap();
            stream.write_all(&answer).await.unwrap();
            drop(held);
        });
        let slept = AtomicU64::new(0);
        let asleep = async {
            sleep(Duration::from_millis(3_500)).await;
            slept.store(600, Ordering::SeqCst);
        };
        let started = Instant::now();

        let (dialed, ()) = tokio::join!(
            dial.dial_by(|| Duration::from_secs(slept.load(Ordering::SeqCst))),
            asleep
        );

        assert!(dialed.is_ok());
        assert_eq!(started.elapsed(), Duration::from_secs(4));
    }

    #[tokio::test(start_paused = true)]
    async fn a_daemon_that_never_answers_times_out() {
        let directory = tempfile::tempdir().unwrap();
        let (dial, listener) = dial_in(&directory);
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            std::future::pending::<()>().await;
            drop(stream);
        });

        let error = dial.dial().await.err().unwrap();

        assert!(
            matches!(
                error,
                DialError::Fleet {
                    failure: TunnelFailure::Timeout,
                    ..
                }
            ),
            "{error:?}"
        );
    }
}
