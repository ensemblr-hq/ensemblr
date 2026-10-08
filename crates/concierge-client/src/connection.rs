//! One connection to the daemon: requests matched to their responses, and
//! updates routed to their subscriptions.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{HANDSHAKE_TIMEOUT, Hello, HelloReply};
use concierge_protocol::{
    ClientFrame, Outcome, PROTOCOL_VERSION, Request, RequestId, Response, ServerFrame, Update,
};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::error::ClientError;

/// Where each frame from the daemon goes.
#[derive(Default)]
struct Routes {
    /// The connection has dropped; nothing more will arrive.
    closed: bool,
    responses: HashMap<RequestId, oneshot::Sender<Outcome>>,
    updates: HashMap<RequestId, mpsc::UnboundedSender<Update>>,
}

/// A connection that finished its handshake.
pub(crate) struct Connection {
    writer: tokio::sync::Mutex<OwnedWriteHalf>,
    next_id: AtomicU64,
    routes: Arc<Mutex<Routes>>,
    reader: JoinHandle<()>,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("closed", &self.is_closed())
            .finish_non_exhaustive()
    }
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
        timeout(
            HANDSHAKE_TIMEOUT,
            handshake(&mut reader, &mut writer, client),
        )
        .await
        .map_err(|_| {
            ClientError::Handshake("it didn't answer the handshake in time".to_owned())
        })??;
        let routes = Arc::new(Mutex::new(Routes::default()));
        Ok(Self {
            writer: tokio::sync::Mutex::new(writer),
            next_id: AtomicU64::new(1),
            reader: tokio::spawn(route(reader, Arc::clone(&routes))),
            routes,
        })
    }

    /// Whether the connection has dropped.
    pub(crate) fn is_closed(&self) -> bool {
        lock(&self.routes).closed
    }

    /// Sends `request` and waits for its response.
    pub(crate) async fn request(&self, request: Request) -> Result<Response, ClientError> {
        let (id, answer) = self.expect_response()?;
        self.send(id, request).await?;
        receive(answer).await
    }

    /// Sends a request that opens a subscription, and waits for its
    /// response. The subscription's updates go to the receiver from the
    /// moment the request leaves, so none can slip past.
    pub(crate) async fn subscribe(
        &self,
        request: Request,
    ) -> Result<(RequestId, Response, mpsc::UnboundedReceiver<Update>), ClientError> {
        let (id, answer) = self.expect_response()?;
        let (updates, received) = mpsc::unbounded_channel();
        lock(&self.routes).updates.insert(id, updates);
        let response = match self.send(id, request).await {
            Ok(()) => receive(answer).await,
            Err(error) => Err(error),
        };
        match response {
            Ok(response) => Ok((id, response, received)),
            Err(error) => {
                self.forget(id);
                Err(error)
            }
        }
    }

    /// Stops routing a subscription's updates.
    pub(crate) fn forget(&self, subscription: RequestId) {
        lock(&self.routes).updates.remove(&subscription);
    }

    fn expect_response(&self) -> Result<(RequestId, oneshot::Receiver<Outcome>), ClientError> {
        let id = RequestId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let (sender, answer) = oneshot::channel();
        let mut routes = lock(&self.routes);
        if routes.closed {
            return Err(ClientError::Disconnected);
        }
        routes.responses.insert(id, sender);
        Ok((id, answer))
    }

    async fn send(&self, id: RequestId, request: Request) -> Result<(), ClientError> {
        let frame = ClientFrame { id, request };
        let written = write_message(&mut *self.writer.lock().await, &frame).await;
        if let Err(error) = written {
            lock(&self.routes).responses.remove(&id);
            tracing::debug!(%error, "couldn't write to the daemon");
            return Err(ClientError::Disconnected);
        }
        Ok(())
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

async fn receive(answer: oneshot::Receiver<Outcome>) -> Result<Response, ClientError> {
    match answer.await {
        Ok(Outcome::Ok(response)) => Ok(response),
        Ok(Outcome::Err(failure)) => Err(ClientError::Daemon(failure)),
        // The reader dropped the sender: the connection is gone.
        Err(_) => Err(ClientError::Disconnected),
    }
}

async fn handshake(
    reader: &mut OwnedReadHalf,
    writer: &mut OwnedWriteHalf,
    client: &str,
) -> Result<(), ClientError> {
    write_message(writer, &Hello::new(client)).await?;
    match read_message(reader).await {
        Ok(Some(HelloReply::Welcome { .. })) => Ok(()),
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

/// Reads frames until the connection drops, and hands each to whoever
/// waits for it.
async fn route(mut reader: OwnedReadHalf, routes: Arc<Mutex<Routes>>) {
    loop {
        match read_message::<ServerFrame, _>(&mut reader).await {
            Ok(Some(ServerFrame::Response { id, outcome })) => {
                let waiting = lock(&routes).responses.remove(&id);
                if let Some(waiting) = waiting {
                    // The caller may have given up on it.
                    let _gone = waiting.send(outcome);
                }
            }
            Ok(Some(ServerFrame::Update {
                subscription,
                update,
            })) => {
                let mut routes = lock(&routes);
                let delivered = routes
                    .updates
                    .get(&subscription)
                    .is_some_and(|updates| updates.send(update).is_ok());
                if !delivered {
                    routes.updates.remove(&subscription);
                }
            }
            Ok(None) => break,
            Err(error) => {
                tracing::debug!(%error, "the connection to the daemon failed");
                break;
            }
        }
    }
    let mut routes = lock(&routes);
    routes.closed = true;
    // Dropping the senders wakes everyone still waiting.
    routes.responses.clear();
    routes.updates.clear();
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_protocol::frame::{read_message, write_message};
    use concierge_protocol::handshake::{Hello, HelloReply};
    use tempfile::TempDir;
    use tokio::net::UnixListener;

    use super::Connection;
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
            match reply {
                Some(reply) => write_message(&mut stream, &reply).await.unwrap(),
                None => std::future::pending().await,
            }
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

    #[tokio::test(start_paused = true)]
    async fn a_daemon_that_never_answers_the_handshake_is_given_up_on() {
        let (_directory, socket) = fake_daemon(None);

        let error = Connection::open(&socket, "test").await.unwrap_err();

        assert!(matches!(error, ClientError::Handshake(_)), "{error:?}");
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
