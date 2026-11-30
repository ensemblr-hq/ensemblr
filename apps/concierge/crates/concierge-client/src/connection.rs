//! One connection to the daemon, on `ensemblr-socket`'s [`Connection`]:
//! this client's dial, its handshake, its request timeout and its errors
//! (ADR 0204).

use std::future::Future;
use std::path::Path;
use std::time::Duration;

use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{HANDSHAKE_TIMEOUT, Hello, HelloReply};
use concierge_protocol::{
    ClientFrame, Failure, FailureKind, Outcome, PROTOCOL_VERSION, Request, RequestId, Response,
    ServerFrame, Update,
};
use ensemblr_socket::{CallError, Incoming, Protocol};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::error::ClientError;

/// How long a request waits for its answer before the daemon counts as
/// stuck. Twice the longest wait a local request has: starting `claude`,
/// whose handshake gets 60 seconds.
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// Concierge's protocol, as `ensemblr-socket` carries it.
enum Wire {}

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

    fn incoming(frame: ServerFrame) -> Incoming<Self> {
        match frame {
            ServerFrame::Response { id, outcome } => Incoming::Response {
                id: id.0,
                outcome: match outcome {
                    Outcome::Ok(response) => Ok(response),
                    Outcome::Err(failure) => Err(failure),
                },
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
        Failure::new(
            FailureKind::InvalidRequest,
            "the request couldn't be sent: it is too large, or it couldn't be written as a message",
        )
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
    /// Connects to `socket` and runs the handshake, introducing this client
    /// as `client`.
    pub(crate) async fn open(socket: &Path, client: &str) -> Result<Self, ClientError> {
        let stream =
            UnixStream::connect(socket)
                .await
                .map_err(|source| ClientError::Unreachable {
                    socket: socket.to_owned(),
                    source,
                })?;
        let (mut reader, mut writer) = stream.into_split();
        let daemon = timeout(
            HANDSHAKE_TIMEOUT,
            handshake(&mut reader, &mut writer, client),
        )
        .await
        .map_err(|_| {
            ClientError::Handshake("it didn't answer the handshake in time".to_owned())
        })??;
        Ok(Self {
            daemon,
            socket: ensemblr_socket::Connection::start(reader, writer),
        })
    }

    /// The version of the daemon on the other end, as it said in its welcome.
    pub(crate) fn daemon_version(&self) -> &str {
        &self.daemon
    }

    /// Whether the connection has dropped.
    pub(crate) fn is_closed(&self) -> bool {
        self.socket.is_closed()
    }

    /// Sends `request` and waits for its response, at most
    /// [`REQUEST_TIMEOUT`] unless it may rightly take longer.
    pub(crate) async fn request(&self, request: Request) -> Result<Response, ClientError> {
        if is_unlimited(&request) {
            return Ok(self.socket.request(request).await?);
        }
        Self::bounded_reply(self.socket.request(request)).await
    }

    /// Sends the restart `request`, distinguishing dispatch rejection from a lost reply.
    pub(crate) async fn request_restart(&self, request: Request) -> Result<Response, ClientError> {
        let reply = self
            .socket
            .try_request(request)
            .map_err(|_| ClientError::NotSent)?;
        Self::bounded_reply(reply).await
    }

    /// Waits at most [`REQUEST_TIMEOUT`] for `reply`, dropping its route on timeout.
    async fn bounded_reply(
        reply: impl Future<Output = Result<Response, CallError<Failure>>>,
    ) -> Result<Response, ClientError> {
        match timeout(REQUEST_TIMEOUT, reply).await {
            Ok(answered) => Ok(answered?),
            Err(_) => Err(ClientError::TimedOut {
                after: REQUEST_TIMEOUT,
            }),
        }
    }

    /// Sends a request that opens a subscription, and waits for its
    /// response. The subscription's updates go to the receiver from the
    /// moment the request leaves, so none can slip past. Dropping the
    /// future after the request left ends the subscription again.
    pub(crate) async fn subscribe(
        &self,
        request: Request,
    ) -> Result<(RequestId, Response, mpsc::Receiver<Update>), ClientError> {
        let (id, response, updates) = self.socket.subscribe(request).await?;
        Ok((RequestId(id), response, updates))
    }

    /// Stops routing a subscription's updates and asks the daemon to stop
    /// sending them, without waiting for it. Does nothing if the reader
    /// already dropped it.
    pub(crate) fn end(&self, subscription: RequestId) {
        self.socket.end(subscription.0);
    }
}

/// Whether the daemon's answer to `request` may rightly take longer than
/// [`REQUEST_TIMEOUT`], so the client sets it no limit of its own: those
/// that wait for a Sync server, as long as the Sync client lets each call
/// take (many minutes for an upload), and those that walk the disk.
const fn is_unlimited(request: &Request) -> bool {
    matches!(
        request,
        Request::Storage
            | Request::TaskStorage { .. }
            | Request::TrashFiles { .. }
            | Request::Publish { .. }
            | Request::PublishedCopies { .. }
            | Request::Unpublish { .. }
            | Request::RemoveFromServer { .. }
            | Request::MoveToAccount(_)
            | Request::AccountReach { .. }
            | Request::CollaboratorKeys(_)
            | Request::Accounts
            | Request::SendAccountCode { .. }
            | Request::SignInAccount { .. }
            | Request::CancelAccountSignIn
            | Request::SignOutAccount { .. }
            | Request::SignOutMachine { .. }
            | Request::AccountKey(_)
    )
}

async fn handshake(
    reader: &mut OwnedReadHalf,
    writer: &mut OwnedWriteHalf,
    client: &str,
) -> Result<String, ClientError> {
    write_message(writer, &Hello::new(client)).await?;
    match read_message(reader).await {
        Ok(Some(HelloReply::Welcome { daemon, .. })) => Ok(daemon),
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
    use std::time::Duration;

    use concierge_protocol::Request;
    use concierge_protocol::frame::{read_message, write_message};
    use concierge_protocol::handshake::{Hello, HelloReply};
    use tempfile::TempDir;
    use tokio::net::UnixListener;
    use tokio::time::timeout;

    use super::{Connection, REQUEST_TIMEOUT};
    use crate::error::ClientError;

    /// Something listening on a socket that reads a hello and answers it
    /// with `reply`, or never answers when it's `None`.
    fn fake_daemon(reply: Option<HelloReply>) -> (TempDir, PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("daemon.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
            if let Some(reply) = reply {
                write_message(&mut stream, &reply).await.unwrap();
            }
            // Keeps the connection open, and answers nothing more.
            std::future::pending::<()>().await;
        });
        (directory, socket)
    }

    #[tokio::test]
    async fn a_daemon_on_another_version_says_why_it_refused() {
        let (_directory, socket) = fake_daemon(Some(HelloReply::Rejected {
            protocol: 99,
            reason: "Update whichever is older.".to_owned(),
        }));

        let error = Connection::open(&socket, "test").await.unwrap_err();

        assert!(
            matches!(&error, ClientError::Incompatible { daemon: 99, .. }),
            "{error:?}"
        );
        assert_eq!(error.to_string(), "Update whichever is older.");
        assert!(!error.is_transient());
    }

    #[tokio::test]
    async fn the_connection_keeps_the_version_the_daemon_welcomed_it_with() {
        let (_directory, socket) = fake_daemon(Some(HelloReply::Welcome {
            protocol: concierge_protocol::PROTOCOL_VERSION,
            daemon: "9.8.7".to_owned(),
        }));

        let connection = Connection::open(&socket, "test").await.unwrap();

        assert_eq!(connection.daemon_version(), "9.8.7");
    }

    #[tokio::test(start_paused = true)]
    async fn a_daemon_that_never_answers_the_handshake_is_given_up_on() {
        let (_directory, socket) = fake_daemon(None);

        let error = Connection::open(&socket, "test").await.unwrap_err();

        assert!(matches!(error, ClientError::Handshake(_)), "{error:?}");
    }

    #[tokio::test]
    async fn a_request_the_daemon_never_answers_times_out() {
        let (_directory, socket) = fake_daemon(Some(HelloReply::Welcome {
            protocol: concierge_protocol::PROTOCOL_VERSION,
            daemon: "stuck".to_owned(),
        }));
        let connection = Connection::open(&socket, "test").await.unwrap();
        tokio::time::pause();

        let answered = timeout(
            Duration::from_hours(24),
            connection.request(Request::ListTasks { archived: false }),
        )
        .await
        .expect("the client never gave up on the request");

        let error = answered.unwrap_err();
        assert!(
            matches!(error, ClientError::TimedOut { after } if after == REQUEST_TIMEOUT),
            "{error:?}"
        );
        assert!(!error.is_transient());
    }

    /// Distinguishes a lost reply from the next restart's rejection by the closed connection.
    #[tokio::test]
    async fn restart_distinguishes_dispatch_rejection_from_reply_loss() {
        use concierge_protocol::{ClientFrame, UpdateRequest};

        let (client, mut daemon) = tokio::net::UnixStream::pair().unwrap();
        let (reader, writer) = client.into_split();
        let connection = Connection {
            socket: ensemblr_socket::Connection::start(reader, writer),
            daemon: "fixture".into(),
        };
        let request = || {
            Request::Updates(UpdateRequest::Restart {
                version: "4.0".into(),
                approved: 0,
            })
        };
        let close_after_request = async move {
            let received: Option<ClientFrame> = read_message(&mut daemon).await.unwrap();
            assert!(received.is_some());
        };
        let (reply, ()) = tokio::join!(connection.request_restart(request()), close_after_request);
        assert!(matches!(reply, Err(ClientError::Disconnected)));
        assert!(matches!(
            connection.request_restart(request()).await,
            Err(ClientError::NotSent)
        ));
    }

    #[tokio::test]
    async fn nothing_on_the_socket_means_the_daemon_isnt_running() {
        let directory = tempfile::tempdir().unwrap();

        let error = Connection::open(&directory.path().join("daemon.sock"), "test")
            .await
            .unwrap_err();

        assert!(
            matches!(error, ClientError::Unreachable { .. }),
            "{error:?}"
        );
        assert!(error.is_transient());
    }
}
