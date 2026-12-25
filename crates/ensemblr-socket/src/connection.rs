//! One connection to a daemon: requests matched to their responses, and
//! updates routed to their subscriptions.
//!
//! Callers never write to the socket themselves. They queue whole frames
//! for a writer task, so a call cancelled halfway can't leave half a frame
//! on the connection everyone shares.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::frame::{FrameError, read_message, write_message};

/// How many updates a subscription holds before its reader falls too far
/// behind. Past that the subscription is dropped and opened again, as the
/// daemon does with a client that doesn't keep up.
const UPDATE_BUFFER: usize = 1024;

/// A protocol's own types, as a [`Connection`] carries them. Ids are the
/// `u64` inside each protocol's `RequestId`.
pub trait Protocol: 'static {
    /// What a client asks for.
    type Request: Send + 'static;
    /// What the daemon answers a request with.
    type Response: Send + 'static;
    /// Why the daemon refused a request.
    type Failure: Send + 'static;
    /// What the daemon pushes to a subscription.
    type Update: Send + 'static;
    /// A request on the wire, under its id.
    type ClientFrame: Serialize + Send + Sync + 'static;
    /// Whatever the daemon sends.
    type ServerFrame: DeserializeOwned + Send + 'static;

    /// Puts `request` on the wire under `id`.
    fn frame(id: u64, request: Self::Request) -> Self::ClientFrame;
    /// The request that ends `subscription`.
    fn unsubscribe(subscription: u64) -> Self::Request;
    /// Where a frame from the daemon goes.
    fn incoming(frame: Self::ServerFrame) -> Incoming<Self>;
    /// The failure a request gets when it couldn't be framed, so it never
    /// left: it was too large, or it couldn't be encoded.
    fn unsendable() -> Self::Failure;
}

/// A frame from the daemon, as [`Protocol::incoming`] reads it.
pub enum Incoming<P: Protocol + ?Sized> {
    /// The answer to the request sent under `id`.
    Response {
        /// The request's id.
        id: u64,
        /// The answer.
        outcome: Result<P::Response, P::Failure>,
    },
    /// Something changed that the subscription opened under `subscription`
    /// covers.
    Update {
        /// The id of the request that opened the subscription.
        subscription: u64,
        /// What changed.
        update: P::Update,
    },
    /// A subscription retired by the daemon without closing other routes.
    Ended {
        /// The retired request's id.
        subscription: u64,
        /// The nontransient reason the view could not open.
        failure: P::Failure,
    },
}

impl<P: Protocol + ?Sized> fmt::Debug for Incoming<P> {
    /// Writes the destination of this frame to `f`, returning its formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, field, id) = match self {
            Self::Response { id, .. } => ("Response", "id", id),
            Self::Ended { subscription, .. } => ("Ended", "subscription", subscription),
            Self::Update { subscription, .. } => ("Update", "subscription", subscription),
        };
        f.debug_struct(name)
            .field(field, id)
            .finish_non_exhaustive()
    }
}

/// Why a call on a [`Connection`] got no response.
#[derive(Debug, PartialEq, Eq)]
pub enum CallError<F> {
    /// The connection dropped, or had already, while the call was in
    /// flight.
    Disconnected,
    /// The daemon refused the request.
    Daemon(F),
}

type Answer<P> = Result<<P as Protocol>::Response, <P as Protocol>::Failure>;
type Reply<P> = Result<<P as Protocol>::Response, CallError<<P as Protocol>::Failure>>;

/// Where each frame from the daemon goes.
struct Routes<P: Protocol> {
    /// The connection has dropped; nothing more will arrive.
    closed: bool,
    responses: HashMap<u64, oneshot::Sender<Answer<P>>>,
    updates: HashMap<u64, mpsc::Sender<P::Update>>,
}

impl<P: Protocol> Default for Routes<P> {
    fn default() -> Self {
        Self {
            closed: false,
            responses: HashMap::new(),
            updates: HashMap::new(),
        }
    }
}

/// Queues frames for the writer task.
struct Outgoing<P: Protocol> {
    frames: mpsc::UnboundedSender<(u64, P::ClientFrame)>,
    next_id: Arc<AtomicU64>,
}

impl<P: Protocol> Clone for Outgoing<P> {
    fn clone(&self) -> Self {
        Self {
            frames: self.frames.clone(),
            next_id: Arc::clone(&self.next_id),
        }
    }
}

impl<P: Protocol> Outgoing<P> {
    fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Queues `request` under `id`. Fails when the writer has stopped.
    fn send(&self, id: u64, request: P::Request) -> Result<(), CallError<P::Failure>> {
        self.frames
            .send((id, P::frame(id, request)))
            .map_err(|_| CallError::Disconnected)
    }

    /// Asks the daemon to end `subscription`. Its answer is ignored, and a
    /// closed connection ends the subscription anyway.
    fn unsubscribe(&self, subscription: u64) {
        let _closed = self.send(self.next_id(), P::unsubscribe(subscription));
    }
}

/// A client's side of a connection whose handshake is done.
pub struct Connection<P: Protocol> {
    outgoing: Outgoing<P>,
    routes: Arc<Mutex<Routes<P>>>,
    reader: JoinHandle<()>,
    /// Aborted with the reader: a write a peer never reads would otherwise
    /// keep the stream and every queued frame.
    writer: JoinHandle<()>,
    /// Turns true once the reader has seen the connection end.
    gone: watch::Receiver<bool>,
}

impl<P: Protocol> fmt::Debug for Connection<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("closed", &self.is_closed())
            .finish_non_exhaustive()
    }
}

impl<P: Protocol> Connection<P> {
    /// Starts the writer and the reader of a connection whose handshake is
    /// done. Needs a tokio runtime.
    pub fn start<R, W>(reader: R, writer: W) -> Self
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        let routes = Arc::new(Mutex::new(Routes::default()));
        let (frames, queued) = mpsc::unbounded_channel();
        let outgoing = Outgoing {
            frames,
            next_id: Arc::new(AtomicU64::new(1)),
        };
        let writer = tokio::spawn(write::<P, W>(writer, queued, Arc::clone(&routes)));
        let (ended, gone) = watch::channel(false);
        Self {
            writer,
            reader: tokio::spawn(route(reader, Arc::clone(&routes), outgoing.clone(), ended)),
            outgoing,
            routes,
            gone,
        }
    }

    /// Whether the connection has dropped.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        lock(&self.routes).closed
    }

    /// Resolves once the daemon has closed the connection.
    pub async fn ended(&self) {
        let mut gone = self.gone.clone();
        // The reader holds the sender until it has said so.
        let _seen = gone.wait_for(|gone| *gone).await;
    }

    /// Sends `request` and waits for its response. Dropping the future
    /// gives up on it: a late answer then finds nobody waiting, and is
    /// dropped.
    ///
    /// The request is queued before this returns, so the future holds only
    /// the wait, never the request.
    ///
    /// # Errors
    ///
    /// [`CallError::Daemon`] when the daemon refused it, or
    /// [`CallError::Disconnected`].
    pub fn request(&self, request: P::Request) -> impl Future<Output = Reply<P>> + Send + '_ {
        let id = self.outgoing.next_id();
        let sent = self.dispatch(id, request);
        let waiting = Waiting {
            routes: &self.routes,
            id,
        };
        async move {
            let _waiting = waiting;
            receive::<P>(sent?).await
        }
    }

    /// Queues `request` and returns the future that waits for its reply.
    /// Once queued, a disconnect leaves delivery uncertain.
    ///
    /// # Errors
    ///
    /// Returns [`CallError::Disconnected`] immediately if the request could not be queued.
    /// Errors from the returned future have the same meaning as in [`Self::request`].
    pub fn try_request(
        &self,
        request: P::Request,
    ) -> Result<impl Future<Output = Reply<P>> + Send + '_, CallError<P::Failure>> {
        let id = self.outgoing.next_id();
        let answer = self.dispatch(id, request)?;
        let waiting = Waiting {
            routes: &self.routes,
            id,
        };
        Ok(async move {
            let _waiting = waiting;
            receive::<P>(answer).await
        })
    }

    /// Sends a request that opens a subscription, and waits for its
    /// response. The subscription's updates go to the receiver from the
    /// moment the request leaves, so none can slip past. Dropping the
    /// future after the request left ends the subscription again.
    ///
    /// # Errors
    ///
    /// As [`Self::request`].
    pub async fn subscribe(
        &self,
        request: P::Request,
    ) -> Result<(crate::Live<P>, P::Response), CallError<P::Failure>> {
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
        let _waiting = Waiting {
            routes: &self.routes,
            id,
        };
        match receive::<P>(answer).await {
            Ok(response) => {
                opening.kept = true;
                Ok((
                    crate::Live::new(Route {
                        id,
                        received,
                        outgoing: self.outgoing.clone(),
                        routes: Arc::clone(&self.routes),
                    }),
                    response,
                ))
            }
            Err(error) => {
                // A refused subscription never started.
                opening.sent = !matches!(error, CallError::Daemon(_));
                Err(error)
            }
        }
    }

    /// Sends `request`, hands each update the daemon pushes under its id
    /// to `each` while it runs, and waits for its response.
    ///
    /// # Errors
    ///
    /// As [`Self::request`].
    pub async fn request_with_updates(
        &self,
        request: P::Request,
        mut each: impl FnMut(P::Update),
    ) -> Result<P::Response, CallError<P::Failure>> {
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
        let mut answer = std::pin::pin!(receive::<P>(self.dispatch(id, request)?));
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
    fn end(&self, subscription: u64) {
        let routed = withdraw(&self.routes, subscription);
        if routed {
            self.outgoing.unsubscribe(subscription);
        }
    }

    /// Stops routing a subscription's updates.
    fn forget(&self, subscription: u64) {
        lock(&self.routes).updates.remove(&subscription);
    }

    /// Routes the answer to `id` back here, then queues `request` under
    /// it. On a closed connection it does neither.
    fn dispatch(
        &self,
        id: u64,
        request: P::Request,
    ) -> Result<oneshot::Receiver<Answer<P>>, CallError<P::Failure>> {
        let (sender, answer) = oneshot::channel();
        {
            let mut routes = lock(&self.routes);
            if routes.closed {
                return Err(CallError::Disconnected);
            }
            routes.responses.insert(id, sender);
        }
        self.outgoing.send(id, request).inspect_err(|_| {
            lock(&self.routes).responses.remove(&id);
        })?;
        Ok(answer)
    }
}

impl<P: Protocol> Drop for Connection<P> {
    fn drop(&mut self) {
        self.reader.abort();
        self.writer.abort();
    }
}

/// An owned update route on its original connection.
pub(crate) struct Route<P: Protocol> {
    id: u64,
    received: mpsc::Receiver<P::Update>,
    outgoing: Outgoing<P>,
    routes: Arc<Mutex<Routes<P>>>,
}

impl<P: Protocol> Route<P> {
    /// Waits for the next buffered update, or EOF after the buffer drains.
    pub(crate) async fn recv(&mut self) -> Option<P::Update> {
        self.received.recv().await
    }
}

impl<P: Protocol> Drop for Route<P> {
    /// Withdraws this route and sends one unsubscribe if it is still active.
    fn drop(&mut self) {
        if withdraw(&self.routes, self.id) {
            self.outgoing.unsubscribe(self.id);
        }
    }
}

/// Removes `id` from `routes`, returning whether its live peer needs notice.
fn withdraw<P: Protocol>(routes: &Mutex<Routes<P>>, id: u64) -> bool {
    let mut routes = lock(routes);
    routes.updates.remove(&id).is_some() && !routes.closed
}

/// A subscription request on its way. Dropped before the daemon accepted
/// it, it stops routing the updates, and ends the subscription if the
/// request left.
struct Opening<'a, P: Protocol> {
    connection: &'a Connection<P>,
    id: u64,
    sent: bool,
    kept: bool,
}

impl<P: Protocol> Drop for Opening<'_, P> {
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

/// A request waiting for its answer. Dropped, it stops waiting; once the
/// answer came, the reader has already removed it.
struct Waiting<'a, P: Protocol> {
    routes: &'a Mutex<Routes<P>>,
    id: u64,
}

impl<P: Protocol> Drop for Waiting<'_, P> {
    fn drop(&mut self) {
        lock(self.routes).responses.remove(&self.id);
    }
}

async fn receive<P: Protocol>(
    answer: oneshot::Receiver<Answer<P>>,
) -> Result<P::Response, CallError<P::Failure>> {
    match answer.await {
        Ok(answer) => answer.map_err(CallError::Daemon),
        // The reader dropped the sender: the connection is gone.
        Err(_) => Err(CallError::Disconnected),
    }
}

/// Writes queued frames, one whole frame at a time, until every sender is
/// gone or the socket fails.
async fn write<P: Protocol, W: AsyncWrite + Unpin>(
    mut writer: W,
    mut queued: mpsc::UnboundedReceiver<(u64, P::ClientFrame)>,
    routes: Arc<Mutex<Routes<P>>>,
) {
    while let Some((id, frame)) = queued.recv().await {
        match write_message(&mut writer, &frame).await {
            Ok(()) => {}
            // Nothing of it went out, so only this request fails.
            Err(error @ (FrameError::BadLength { .. } | FrameError::Unwritable(_))) => {
                tracing::warn!(%error, id, "a request couldn't be framed; failing it");
                let mut routes = lock(&routes);
                routes.updates.remove(&id);
                if let Some(waiting) = routes.responses.remove(&id) {
                    let _gone = waiting.send(Err(P::unsendable()));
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

/// Reads `reader` into `routes`, sending overflow withdrawals through `outgoing`.
/// Retires only the named route on Ended and signals `ended` when the connection closes.
async fn route<P: Protocol, R: AsyncRead + Unpin>(
    mut reader: R,
    routes: Arc<Mutex<Routes<P>>>,
    outgoing: Outgoing<P>,
    ended: watch::Sender<bool>,
) {
    loop {
        match read_message::<P::ServerFrame, _>(&mut reader).await {
            Ok(Some(frame)) => match P::incoming(frame) {
                Incoming::Ended {
                    subscription,
                    failure,
                } => {
                    let waiting = {
                        let mut routes = lock(&routes);
                        routes.updates.remove(&subscription);
                        routes.responses.remove(&subscription)
                    };
                    if let Some(waiting) = waiting {
                        let _gone = waiting.send(Err(failure));
                    }
                }
                Incoming::Response { id, outcome } => {
                    let waiting = lock(&routes).responses.remove(&id);
                    if let Some(waiting) = waiting {
                        // The caller may have given up on it.
                        let _gone = waiting.send(outcome);
                    }
                }
                Incoming::Update {
                    subscription,
                    update,
                } => deliver(&routes, &outgoing, subscription, update),
            },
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
fn deliver<P: Protocol>(
    routes: &Mutex<Routes<P>>,
    outgoing: &Outgoing<P>,
    subscription: u64,
    update: P::Update,
) {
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
        tracing::debug!(subscription, "a subscription fell behind; dropping it");
        outgoing.unsubscribe(subscription);
    }
}

/// Marks the connection closed. Dropping the senders wakes everyone still
/// waiting.
fn close<P: Protocol>(routes: &Mutex<Routes<P>>) {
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
    use std::time::Duration;

    use tokio::io::{DuplexStream, ReadHalf, WriteHalf, duplex, split};
    use tokio::time::timeout;

    use super::{CallError, Connection, Incoming, Protocol, lock};
    use crate::frame::{MAX_FRAME, read_message, write_message};

    /// A protocol of strings: a request is its text, and the daemon answers
    /// with the same text.
    enum Echo {}

    impl Protocol for Echo {
        type Request = String;
        type Response = String;
        type Failure = String;
        type Update = String;
        type ClientFrame = (u64, String);
        type ServerFrame = (u64, String);

        fn frame(id: u64, request: String) -> (u64, String) {
            (id, request)
        }

        fn unsubscribe(subscription: u64) -> String {
            format!("unsubscribe {subscription}")
        }

        /// Maps a scripted daemon frame to the route under `id`.
        fn incoming((id, text): (u64, String)) -> Incoming<Self> {
            match text.as_str() {
                "ended" => Incoming::Ended {
                    subscription: id,
                    failure: "too large".into(),
                },
                "update" => Incoming::Update {
                    subscription: id,
                    update: text,
                },
                _ => Incoming::Response {
                    id,
                    outcome: Ok(text),
                },
            }
        }

        fn unsendable() -> String {
            "unsendable".to_owned()
        }
    }

    type Daemon = (ReadHalf<DuplexStream>, WriteHalf<DuplexStream>);

    /// A connection, and the daemon's end of it.
    fn connected() -> (Connection<Echo>, Daemon) {
        let (client, daemon) = duplex(64 * 1024);
        let (reader, writer) = split(client);
        (Connection::start(reader, writer), split(daemon))
    }

    /// Answers every request with its own text.
    async fn echo((mut reader, mut writer): Daemon) {
        while let Some(frame) = read_message::<(u64, String), _>(&mut reader).await.unwrap() {
            write_message(&mut writer, &frame).await.unwrap();
        }
    }

    /// Early retirement fails the opener; late retirement drains its prefix without echoing unsubscribe.
    #[tokio::test]
    async fn retirement_is_local_to_one_route() {
        let (connection, (mut reader, mut writer)) = connected();
        let early = connection.subscribe("open".into());
        tokio::pin!(early);
        let early_id = tokio::select! {
            result = &mut early => panic!("unexpected open {result:?}"),
            request = read_message::<(u64, String), _>(&mut reader) => request.unwrap().unwrap().0,
        };
        write_message(&mut writer, &(early_id, "ended"))
            .await
            .unwrap();
        assert!(matches!(early.await, Err(CallError::Daemon(reason)) if reason == "too large"));
        let later = connection.subscribe("open again".into());
        tokio::pin!(later);
        let id = tokio::select! {
            result = &mut later => panic!("unexpected open {result:?}"),
            request = read_message::<(u64, String), _>(&mut reader) => request.unwrap().unwrap().0,
        };
        write_message(&mut writer, &(id, "opened")).await.unwrap();
        let (mut live, _) = later.await.unwrap();
        write_message(&mut writer, &(id, "update")).await.unwrap();
        write_message(&mut writer, &(id, "ended")).await.unwrap();
        write_message(&mut writer, &(id, "update")).await.unwrap();
        assert_eq!(
            live.next(
                || std::future::pending::<Result<(crate::Live<Echo>, ()), String>>(),
                |_| false
            )
            .await
            .unwrap(),
            crate::Step::Update("update".into())
        );
        assert_eq!(
            live.next(
                || std::future::pending::<Result<(crate::Live<Echo>, ()), String>>(),
                |_| false
            )
            .await
            .unwrap(),
            crate::Step::Disconnected
        );
        let independent = connection.request("independent".into());
        tokio::pin!(independent);
        let request = tokio::select! {
            result = &mut independent => panic!("unexpected reply {result:?}"),
            request = read_message::<(u64, String), _>(&mut reader) => request.unwrap().unwrap(),
        };
        assert_eq!(request.1, "independent");
        write_message(&mut writer, &request).await.unwrap();
        assert_eq!(independent.await.unwrap(), "independent");
    }

    /// Distinguishes a closed writer queue from a daemon that drops the reply after reading.
    #[tokio::test]
    async fn dispatch_rejection_is_distinct_from_losing_the_reply() {
        let (connection, (mut reader, writer)) = connected();
        let reply = connection.try_request("restart".into()).unwrap();
        let received = read_message::<(u64, String), _>(&mut reader).await.unwrap();
        assert_eq!(received.unwrap().1, "restart");
        drop((reader, writer));
        assert_eq!(reply.await, Err(CallError::Disconnected));
        assert!(matches!(
            connection.try_request("restart".into()),
            Err(CallError::Disconnected)
        ));
    }

    #[tokio::test]
    async fn a_request_too_big_to_frame_fails_alone() {
        let (connection, daemon) = connected();
        tokio::spawn(echo(daemon));

        let refused = connection.request("x".repeat(MAX_FRAME as usize + 1)).await;
        let later = connection.request("later".to_owned()).await;

        assert_eq!(refused, Err(CallError::Daemon("unsendable".to_owned())));
        assert_eq!(later, Ok("later".to_owned()));
        assert!(!connection.is_closed());
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_given_up_on_stops_waiting_for_its_answer() {
        // The daemon reads nothing and answers nothing.
        let (connection, _daemon) = connected();

        let given_up = timeout(
            Duration::from_secs(1),
            connection.request("stuck".to_owned()),
        )
        .await;

        assert!(given_up.is_err(), "{given_up:?}");
        assert!(lock(&connection.routes).responses.is_empty());
    }

    /// A writer whose every write stays pending, and that says when it is
    /// dropped.
    struct Stalled(Option<tokio::sync::oneshot::Sender<()>>);

    impl tokio::io::AsyncWrite for Stalled {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            _: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::task::Poll::Pending
        }

        fn poll_flush(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Pending
        }

        fn poll_shutdown(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Pending
        }
    }

    impl Drop for Stalled {
        fn drop(&mut self) {
            if let Some(dropped) = self.0.take() {
                let _gone = dropped.send(());
            }
        }
    }

    #[tokio::test]
    async fn dropping_the_connection_lets_go_of_a_stalled_write() {
        let (dropped, writer_gone) = tokio::sync::oneshot::channel();
        let (client, _daemon) = duplex(64);
        let (reader, _) = split(client);
        let connection = Connection::<Echo>::start(reader, Stalled(Some(dropped)));
        let stuck = connection.request("stuck".to_owned());
        assert!(timeout(Duration::from_millis(50), stuck).await.is_err());

        drop(connection);

        assert!(
            timeout(Duration::from_secs(5), writer_gone).await.is_ok(),
            "the writer kept its stream"
        );
    }

    #[tokio::test]
    async fn a_closed_connection_ends_every_call() {
        let (connection, daemon) = connected();
        drop(daemon);

        connection.ended().await;

        assert!(connection.is_closed());
        assert_eq!(
            connection.request("late".to_owned()).await,
            Err(CallError::Disconnected)
        );
    }
}
