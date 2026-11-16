//! One connection to the daemon: requests matched to their responses, and
//! updates routed to their subscriptions.
//!
//! Callers never write to the socket themselves. They queue whole frames
//! for a writer task, so a call cancelled halfway can't leave half a frame
//! on the connection everyone shares.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_protocol::frame::{FrameError, read_message, write_message};
use ensemblr_protocol::handshake::{HANDSHAKE_TIMEOUT, Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, Failure, Outcome, PROTOCOL_VERSION, Request, RequestId, Response, ServerFrame,
    Update,
};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::dial::{Dial, DialError, Reader, Writer};
use crate::error::ClientError;

/// How many updates a subscription holds before its reader falls too far
/// behind. Past that the subscription is dropped and opened again, as the
/// daemon does with a client that doesn't keep up.
pub(crate) const UPDATE_BUFFER: usize = 1024;

/// Where each frame from the daemon goes.
#[derive(Default)]
struct Routes {
    /// The connection has dropped; nothing more will arrive.
    closed: bool,
    responses: HashMap<RequestId, oneshot::Sender<Outcome>>,
    updates: HashMap<RequestId, mpsc::Sender<Update>>,
}

/// Queues frames for the writer task.
#[derive(Clone)]
struct Outgoing {
    frames: mpsc::UnboundedSender<ClientFrame>,
    next_id: Arc<AtomicU64>,
}

impl Outgoing {
    fn next_id(&self) -> RequestId {
        RequestId(self.next_id.fetch_add(1, Ordering::Relaxed))
    }

    /// Queues `request` under `id`. Fails when the writer has stopped.
    fn send(&self, id: RequestId, request: Request) -> Result<(), ClientError> {
        self.frames
            .send(ClientFrame { id, request })
            .map_err(|_| ClientError::Disconnected)
    }

    /// Asks the daemon to end `subscription`. Its answer is ignored, and a
    /// closed connection ends the subscription anyway.
    fn unsubscribe(&self, subscription: RequestId) {
        let _closed = self.send(self.next_id(), Request::Unsubscribe { subscription });
    }
}

/// A connection that finished its handshake.
pub(crate) struct Connection {
    /// The daemon's own version, from its welcome.
    daemon: String,
    outgoing: Outgoing,
    routes: Arc<Mutex<Routes>>,
    reader: JoinHandle<()>,
    /// Turns true once the reader has seen the connection end.
    gone: watch::Receiver<bool>,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("closed", &self.is_closed())
            .finish_non_exhaustive()
    }
}

impl Connection {
    /// Dials `route` and runs the handshake, introducing this client as
    /// `client`.
    pub(crate) async fn open(route: &dyn Dial, client: &str) -> Result<Self, ClientError> {
        let (mut reader, mut writer) = route.dial().await.map_err(|error| match error {
            // What `connect_or_start` matches on to start the daemon.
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
        Ok(Self::run(daemon, reader, writer))
    }

    /// Starts the writer and the reader of a connection whose handshake is
    /// done.
    fn run(daemon: String, reader: Reader, writer: Writer) -> Self {
        let routes = Arc::new(Mutex::new(Routes::default()));
        let (frames, queued) = mpsc::unbounded_channel();
        let outgoing = Outgoing {
            frames,
            next_id: Arc::new(AtomicU64::new(1)),
        };
        // The writer stops once every sender is gone: when the connection
        // and its reader are.
        tokio::spawn(write(writer, queued, Arc::clone(&routes)));
        let (ended, gone) = watch::channel(false);
        Self {
            daemon,
            reader: tokio::spawn(route(reader, Arc::clone(&routes), outgoing.clone(), ended)),
            outgoing,
            routes,
            gone,
        }
    }

    /// The version of the daemon on the other end, as it said in its welcome.
    pub(crate) fn daemon_version(&self) -> &str {
        &self.daemon
    }

    /// Whether the connection has dropped.
    pub(crate) fn is_closed(&self) -> bool {
        lock(&self.routes).closed
    }

    /// Resolves once the daemon has closed the connection.
    pub(crate) async fn ended(&self) {
        let mut gone = self.gone.clone();
        // The reader holds the sender until it has said so.
        let _seen = gone.wait_for(|gone| *gone).await;
    }

    /// Sends `request` and waits for its response.
    pub(crate) async fn request(&self, request: Request) -> Result<Response, ClientError> {
        receive(self.dispatch(self.outgoing.next_id(), request)?).await
    }

    /// Sends a request that opens a subscription, and waits for its
    /// response. The subscription's updates go to the receiver from the
    /// moment the request leaves, so none can slip past. Dropping the
    /// future after the request left ends the subscription again.
    pub(crate) async fn subscribe(
        &self,
        request: Request,
    ) -> Result<(RequestId, Response, mpsc::Receiver<Update>), ClientError> {
        let id = self.outgoing.next_id();
        let (updates, received) = mpsc::channel(UPDATE_BUFFER);
        lock(&self.routes).updates.insert(id, updates);
        let mut opening = Opening {
            connection: self,
            id,
            sent: false,
            kept: false,
        };
        let answer = self.dispatch(id, request)?;
        opening.sent = true;
        match receive(answer).await {
            Ok(response) => {
                opening.kept = true;
                Ok((id, response, received))
            }
            Err(error) => {
                // A refused subscription never started.
                opening.sent = !matches!(error, ClientError::Daemon(_));
                Err(error)
            }
        }
    }

    /// Sends `request`, hands each update the daemon pushes under its id
    /// to `each` while it runs, and waits for its response: a clone's log.
    pub(crate) async fn request_with_updates(
        &self,
        request: Request,
        mut each: impl FnMut(Update),
    ) -> Result<Response, ClientError> {
        let id = self.outgoing.next_id();
        let (updates, mut received) = mpsc::channel(UPDATE_BUFFER);
        lock(&self.routes).updates.insert(id, updates);
        // Stops routing its updates however this ends, cancelled included.
        let _routed = Opening {
            connection: self,
            id,
            sent: false,
            kept: false,
        };
        let mut answer = std::pin::pin!(receive(self.dispatch(id, request)?));
        let answered = loop {
            tokio::select! {
                biased;
                Some(update) = received.recv() => each(update),
                answered = &mut answer => break answered,
            }
        };
        // The daemon sends every update before the answer.
        while let Ok(update) = received.try_recv() {
            each(update);
        }
        answered
    }

    /// Stops routing a subscription's updates and asks the daemon to stop
    /// sending them, without waiting for it. Does nothing if the reader
    /// already dropped it.
    pub(crate) fn end(&self, subscription: RequestId) {
        let routed = {
            let mut routes = lock(&self.routes);
            routes.updates.remove(&subscription).is_some() && !routes.closed
        };
        if routed {
            self.outgoing.unsubscribe(subscription);
        }
    }

    /// Stops routing a subscription's updates.
    fn forget(&self, subscription: RequestId) {
        lock(&self.routes).updates.remove(&subscription);
    }

    /// Routes the answer to `id` back here, then queues `request` under
    /// it. On a closed connection it does neither.
    fn dispatch(
        &self,
        id: RequestId,
        request: Request,
    ) -> Result<oneshot::Receiver<Outcome>, ClientError> {
        let (sender, answer) = oneshot::channel();
        {
            let mut routes = lock(&self.routes);
            if routes.closed {
                return Err(ClientError::Disconnected);
            }
            routes.responses.insert(id, sender);
        }
        self.outgoing.send(id, request).inspect_err(|_| {
            lock(&self.routes).responses.remove(&id);
        })?;
        Ok(answer)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

/// A subscription request on its way. Dropped before the daemon accepted
/// it, it stops routing the updates, and ends the subscription if the
/// request left.
struct Opening<'a> {
    connection: &'a Connection,
    id: RequestId,
    sent: bool,
    kept: bool,
}

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        if self.kept {
            return;
        }
        if self.sent {
            self.connection.end(self.id);
        } else {
            self.connection.forget(self.id);
        }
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
    reader: &mut Reader,
    writer: &mut Writer,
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

/// Writes queued frames, one whole frame at a time, until every sender is
/// gone or the socket fails.
async fn write(
    mut writer: Writer,
    mut queued: mpsc::UnboundedReceiver<ClientFrame>,
    routes: Arc<Mutex<Routes>>,
) {
    while let Some(frame) = queued.recv().await {
        match write_message(&mut writer, &frame).await {
            Ok(()) => {}
            // Nothing of it went out, so only this request fails.
            Err(error @ (FrameError::BadLength { .. } | FrameError::Unwritable(_))) => {
                tracing::warn!(%error, id = %frame.id, "a request couldn't be framed; failing it");
                let mut routes = lock(&routes);
                routes.updates.remove(&frame.id);
                if let Some(waiting) = routes.responses.remove(&frame.id) {
                    let _gone = waiting.send(Outcome::Err(Failure::InvalidRequest {
                        field: "request".to_owned(),
                    }));
                }
            }
            Err(error) => {
                tracing::debug!(%error, "couldn't write to the daemon");
                close(&routes);
                return;
            }
        }
    }
}

/// Reads frames until the connection drops, and hands each to whoever
/// waits for it.
async fn route(
    mut reader: Reader,
    routes: Arc<Mutex<Routes>>,
    outgoing: Outgoing,
    ended: watch::Sender<bool>,
) {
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
            })) => deliver(&routes, &outgoing, subscription, update),
            Ok(None) => break,
            Err(error) => {
                tracing::debug!(%error, "the connection to the daemon failed");
                break;
            }
        }
    }
    close(&routes);
    ended.send_replace(true);
}

/// Hands `update` to its subscription. A subscription whose reader has
/// fallen [`UPDATE_BUFFER`] updates behind is dropped: its reader sees it
/// end once it catches up, and opens it again.
fn deliver(routes: &Mutex<Routes>, outgoing: &Outgoing, subscription: RequestId, update: Update) {
    let mut routes = lock(routes);
    let Some(updates) = routes.updates.get(&subscription) else {
        return;
    };
    let behind = match updates.try_send(update) {
        Ok(()) => return,
        Err(TrySendError::Full(_)) => true,
        // Its reader has gone.
        Err(TrySendError::Closed(_)) => false,
    };
    routes.updates.remove(&subscription);
    if behind {
        tracing::debug!(%subscription, "a subscription fell behind; dropping it");
        outgoing.unsubscribe(subscription);
    }
}

/// Marks the connection closed. Dropping the senders wakes everyone still
/// waiting.
fn close(routes: &Mutex<Routes>) {
    *lock(routes) = Routes {
        closed: true,
        ..Routes::default()
    };
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
    async fn a_request_too_big_to_frame_fails_alone() {
        use ensemblr_protocol::{ClientFrame, Failure, Outcome, Request, Response, ServerFrame};

        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("daemon.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        tokio::spawn(async move {
            let mut stream = listener.accept().await.unwrap().0;
            let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
            let welcome = HelloReply::Welcome {
                protocol: ensemblr_protocol::PROTOCOL_VERSION,
                daemon: "test".to_owned(),
            };
            write_message(&mut stream, &welcome).await.unwrap();
            while let Some(frame) = read_message::<ClientFrame, _>(&mut stream).await.unwrap() {
                let reply = ServerFrame::Response {
                    id: frame.id,
                    outcome: Outcome::Ok(Response::Done),
                };
                write_message(&mut stream, &reply).await.unwrap();
            }
        });
        let connection = Connection::open(&SocketDial { socket }, "test")
            .await
            .unwrap();

        let huge = Request::CloneProject {
            repository: "x".repeat(ensemblr_protocol::frame::MAX_FRAME as usize + 1),
            destination: None,
        };
        let refused = connection.request(huge).await.unwrap_err();
        let later = connection.request(Request::Stop).await;

        assert!(
            matches!(refused, ClientError::Daemon(Failure::InvalidRequest { .. })),
            "{refused:?}"
        );
        assert!(matches!(later, Ok(Response::Done)), "{later:?}");
        assert!(!connection.is_closed());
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
