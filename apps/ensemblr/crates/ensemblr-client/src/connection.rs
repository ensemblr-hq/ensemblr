//! One connection to the daemon, on `ensemblr-socket`'s [`Connection`]:
//! this client's dial, its handshake and its errors (ADR 0204).

use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{AGENT_PROCESS, HANDSHAKE_TIMEOUT, Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, Failure, Outcome, PROTOCOL_VERSION, Request, RequestId, Response, ServerFrame,
    Update,
};
use ensemblr_socket::{CallError, Incoming, Protocol, Pulse};
use std::time::Duration;
use tokio::time::timeout;

use crate::dial::{Dial, DialError, Reader, Writer};
use crate::error::ClientError;

/// Asks a daemon on another Machine for a sign of life. The two waits
/// together keep a Machine that fell asleep from counting as connected for
/// more than 45 seconds (PS-527). Once this Machine woke from a sleep, the
/// daemon is asked at once and has 3 seconds (ADR 0334). `Status` is the
/// smallest request every daemon of this protocol version answers.
const PULSE: Pulse<Wire> = Pulse {
    quiet: Duration::from_secs(15),
    patience: Duration::from_secs(25),
    ask: || Request::Status,
    woken: Duration::from_secs(3),
    slept: ensemblr_host::awake::slept,
};

/// Ensemblr's protocol, as `ensemblr-socket` carries it.
pub(crate) enum Wire {}

/// An owned subscription on this protocol.
pub(crate) type Live = ensemblr_socket::Live<Wire>;

impl Protocol for Wire {
    type Request = Request;
    type Response = Response;
    type Failure = Failure;
    type Update = Update;
    type ClientFrame = ClientFrame;
    type ServerFrame = ServerFrame;

    fn frame(id: u64, request: Request) -> ClientFrame {
        ClientFrame {
            id: RequestId(id),
            request,
        }
    }

    fn unsubscribe(subscription: u64) -> Request {
        Request::Unsubscribe {
            subscription: RequestId(subscription),
        }
    }

    /// Routes `frame` to its response, update or terminal subscription failure.
    fn incoming(frame: ServerFrame) -> Incoming<Self> {
        match frame {
            ServerFrame::Response { id, outcome } => Incoming::Response {
                id: id.0,
                outcome: match outcome {
                    Outcome::Ok(response) => Ok(response),
                    Outcome::Err(failure) => Err(failure),
                },
            },
            ServerFrame::SubscriptionEnded { subscription } => Incoming::Ended {
                subscription: subscription.0,
                failure: Failure::Internal,
            },
            ServerFrame::Update {
                subscription,
                update,
            } => Incoming::Update {
                subscription: subscription.0,
                update,
            },
        }
    }

    fn unsendable() -> Failure {
        Failure::InvalidRequest {
            field: "request".to_owned(),
        }
    }
}

impl From<CallError<Failure>> for ClientError {
    fn from(error: CallError<Failure>) -> Self {
        match error {
            CallError::Disconnected => Self::Disconnected,
            CallError::Daemon(failure) => Self::Daemon(failure),
        }
    }
}

/// A connection that finished its handshake.
#[derive(Debug)]
pub(crate) struct Connection {
    /// The daemon's own version, from its welcome.
    daemon: String,
    socket: ensemblr_socket::Connection<Wire>,
}

impl Connection {
    /// Dials `route` and runs the handshake, introducing this client as
    /// `client`. A connection to another Machine ends once its daemon stays
    /// silent ([`PULSE`]).
    ///
    /// # Errors
    ///
    /// The route failed, or the daemon refused or timed out. A socket nobody
    /// answers is [`ClientError::Unreachable`], which `connect_or_start`
    /// matches on to start the daemon.
    pub(crate) async fn open(route: &dyn Dial, client: &str) -> Result<Self, ClientError> {
        let (mut reader, mut writer) = route.dial().await.map_err(|error| match error {
            DialError::Socket { socket, source } => ClientError::Unreachable { socket, source },
            other => ClientError::Unroutable(other),
        })?;
        let daemon = timeout(
            HANDSHAKE_TIMEOUT,
            handshake(&mut reader, &mut writer, client),
        )
        .await
        .map_err(|_| {
            ClientError::Handshake("it didn't answer the handshake in time".to_owned())
        })??;
        let socket = if route.can_go_silent() {
            ensemblr_socket::Connection::start_watched(reader, writer, PULSE)
        } else {
            ensemblr_socket::Connection::start(reader, writer)
        };
        Ok(Self { daemon, socket })
    }

    /// The version of the daemon on the other end, as it said in its welcome.
    pub(crate) fn daemon_version(&self) -> &str {
        &self.daemon
    }

    /// Whether the connection has dropped.
    pub(crate) fn is_closed(&self) -> bool {
        self.socket.is_closed()
    }

    /// Resolves once the daemon has closed the connection.
    pub(crate) async fn ended(&self) {
        self.socket.ended().await;
    }

    /// Sends `request` and waits for its response.
    pub(crate) async fn request(&self, request: Request) -> Result<Response, ClientError> {
        Ok(self.socket.request(request).await?)
    }

    /// Sends the restart `request`, distinguishing dispatch rejection from a lost reply.
    pub(crate) async fn request_restart(&self, request: Request) -> Result<Response, ClientError> {
        let reply = self
            .socket
            .try_request(request)
            .map_err(|_| ClientError::NotSent)?;
        Ok(reply.await?)
    }

    /// Sends a request that opens a subscription, and waits for its
    /// response. The subscription's updates go to the receiver from the
    /// moment the request leaves, so none can slip past. Dropping the
    /// future after the request left ends the subscription again. `opened`
    /// projects its answer; an unexpected answer withdraws the route.
    /// Returns the owned route and projected state, or a client error.
    pub(crate) async fn subscribe<T>(
        &self,
        request: Request,
        opened: impl FnOnce(Response) -> Option<T>,
    ) -> Result<(Live, T), ClientError> {
        self.socket
            .subscribe_as(request, opened)
            .await?
            .ok_or(ClientError::Unexpected)
    }

    /// Sends `request`, hands each update the daemon pushes under its id
    /// to `each` while it runs, and waits for its response: a clone's log.
    pub(crate) async fn request_with_updates(
        &self,
        request: Request,
        each: impl FnMut(Update),
    ) -> Result<Response, ClientError> {
        Ok(self.socket.request_with_updates(request, each).await?)
    }
}

/// Sends the named client's hello and returns the daemon version from its
/// welcome, or the handshake failure.
async fn handshake(
    reader: &mut Reader,
    writer: &mut Writer,
    client: &str,
) -> Result<String, ClientError> {
    write_message(writer, &Hello::new(client)).await?;
    match read_message(reader).await {
        Ok(Some(HelloReply::Welcome { daemon, .. })) => Ok(daemon),
        Ok(Some(HelloReply::Rejected { reason, .. })) if reason == AGENT_PROCESS => {
            Err(ClientError::AgentProcess)
        }
        Ok(Some(HelloReply::Rejected { protocol, reason })) => Err(ClientError::Incompatible {
            daemon: protocol,
            reason,
        }),
        Ok(None) => Err(ClientError::Handshake(
            "it hung up during the handshake".to_owned(),
        )),
        Err(error) => Err(ClientError::Handshake(format!(
            "its answer to protocol version {PROTOCOL_VERSION}'s hello didn't read: {error}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_protocol::frame::{read_message, write_message};
    use ensemblr_protocol::handshake::{Hello, HelloReply};
    use tempfile::TempDir;
    use tokio::net::UnixListener;

    use super::Connection;
    use crate::dial::SocketDial;
    use crate::error::ClientError;

    /// Something listening on a socket that reads a hello and answers it
    /// with `reply`, or never answers when it's `None`.
    fn fake_daemon(reply: Option<HelloReply>) -> (TempDir, PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("daemon.sock");
        tokio::spawn(answer_hello(UnixListener::bind(&socket).unwrap(), reply));
        (directory, socket)
    }

    async fn answer_hello(listener: UnixListener, reply: Option<HelloReply>) {
        let mut stream = listener.accept().await.unwrap().0;
        let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
        let Some(reply) = reply else {
            return std::future::pending().await;
        };
        write_message(&mut stream, &reply).await.unwrap();
    }

    #[tokio::test]
    async fn a_daemon_on_another_version_says_why_it_refused() {
        let (_directory, socket) = fake_daemon(Some(HelloReply::Rejected {
            protocol: 99,
            reason: "protocol_mismatch".to_owned(),
        }));

        let error = Connection::open(&SocketDial { socket }, "test")
            .await
            .unwrap_err();

        assert!(
            matches!(&error, ClientError::Incompatible { daemon: 99, .. }),
            "{error:?}"
        );
        assert!(error.to_string().contains("protocol_mismatch"), "{error}");
        assert!(!error.is_transient());
    }

    #[tokio::test]
    async fn the_connection_keeps_the_version_the_daemon_welcomed_it_with() {
        let (_directory, socket) = fake_daemon(Some(HelloReply::Welcome {
            protocol: ensemblr_protocol::PROTOCOL_VERSION,
            daemon: "9.8.7".to_owned(),
        }));

        let connection = Connection::open(&SocketDial { socket }, "test")
            .await
            .unwrap();

        assert_eq!(connection.daemon_version(), "9.8.7");
    }

    #[tokio::test(start_paused = true)]
    async fn a_daemon_that_never_answers_the_handshake_is_given_up_on() {
        let (_directory, socket) = fake_daemon(None);

        let error = Connection::open(&SocketDial { socket }, "test")
            .await
            .unwrap_err();

        assert!(matches!(error, ClientError::Handshake(_)), "{error:?}");
    }

    #[tokio::test]
    async fn nothing_on_the_socket_means_the_daemon_isnt_running() {
        let directory = tempfile::tempdir().unwrap();

        let error = Connection::open(
            &SocketDial {
                socket: directory.path().join("daemon.sock"),
            },
            "test",
        )
        .await
        .unwrap_err();

        assert!(
            matches!(error, ClientError::Unreachable { .. }),
            "{error:?}"
        );
        assert!(error.is_transient());
    }
}
