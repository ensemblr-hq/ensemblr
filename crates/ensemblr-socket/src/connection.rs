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
use tokio::task::{AbortHandle, JoinHandle};

use crate::frame::{FrameError, read_message, write_message};

mod pulse;

pub use pulse::Pulse;
use pulse::{Paced, Question, Watched};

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
    writer: AbortHandle,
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
        Self::launch(writer, |_, _| reader)
    }

    /// [`Self::start`], for a daemon that can go silent without closing the
    /// connection, as one on a Machine that fell asleep does: `pulse` says
    /// when it is asked for a sign of life and when the connection ends
    /// without one.
    pub fn start_watched<R, W>(reader: R, writer: W, pulse: Pulse<P>) -> Self
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        Self::launch(writer, |outgoing, question| {
            let (outgoing, asking) = (outgoing.clone(), Arc::clone(question));
            Watched::new(reader, pulse, Arc::clone(question), move |request| {
                let id = outgoing.next_id();
                asking.ask(id);
                let _closed = outgoing.send(id, request);
            })
        })
    }

    /// Starts the writer on `writer`, and the reader on what `reader` makes
    /// of the queue the writer empties and of what the writer says of a
    /// question in it.
    fn launch<R, W>(writer: W, reader: impl FnOnce(&Outgoing<P>, &Arc<Question>) -> R) -> Self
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
        let question = Arc::<Question>::default();
        let reader = reader(&outgoing, &question);
        let writer = tokio::spawn(write::<P, W>(
            Paced { writer, question },
            queued,
            Arc::clone(&routes),
        ));
        let (ended, gone) = watch::channel(false);
        Self {
            writer: writer.abort_handle(),
            reader: tokio::spawn(route(
                reader,
                Arc::clone(&routes),
                outgoing.clone(),
                writer,
                ended,
            )),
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

    /// [`Self::subscribe`], with the daemon's answer projected by `opened`:
    /// the subscription's route and the state it opened with, or `None`, with
    /// the subscription ended, when `opened` doesn't know the answer.
    ///
    /// # Errors
    ///
    /// As [`Self::request`].
    pub async fn subscribe_as<T>(
        &self,
        request: P::Request,
        opened: impl FnOnce(P::Response) -> Option<T>,
    ) -> Result<Option<(crate::Live<P>, T)>, CallError<P::Failure>> {
        let (live, response) = self.subscribe(request).await?;
        Ok(opened(response).map(|state| (live, state)))
    }

    /// Sends a request that opens a subscription, and waits for its
    /// response. The subscription's updates go to the receiver from the
    /// moment the request leaves, so none can slip past. Dropping the
    /// future after the request left ends the subscription again. A refusal
    /// withdraws the route without sending an unsubscribe.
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
/// gone or the socket fails. Says when a question went out. A request that
/// can't be framed fails alone, since nothing of it went out.
async fn write<P: Protocol, W: AsyncWrite + Unpin>(
    mut writer: Paced<W>,
    mut queued: mpsc::UnboundedReceiver<(u64, P::ClientFrame)>,
    routes: Arc<Mutex<Routes<P>>>,
) {
    while let Some((id, frame)) = queued.recv().await {
        match write_message(&mut writer, &frame).await {
            Ok(()) => writer.question.sent(id),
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
/// It ends `writer` before that: a caller that hears the connection dropped
/// may ask again elsewhere, so nothing still queued may leave afterwards.
async fn route<P: Protocol, R: AsyncRead + Unpin>(
    mut reader: R,
    routes: Arc<Mutex<Routes<P>>>,
    outgoing: Outgoing<P>,
    writer: JoinHandle<()>,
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
    writer.abort();
    let _ended = writer.await;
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
mod tests;
