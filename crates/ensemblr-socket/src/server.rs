//! The daemon side of a framed connection, with protocol-specific dispatch.
use crate::frame::{self, FrameError};
use serde::{Serialize, de::DeserializeOwned};
use std::future::Future;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;
mod outbox;
pub use outbox::{Outbox, Subscriber};
/// The number of frames a slow connection can retain.
const OUTBOX_CAPACITY: usize = 4096;
/// The independent requests allowed before the reader pauses.
const MAX_IN_FLIGHT: usize = 256;
/// The entire closing writer drain, including an active write.
const DRAIN: Duration = Duration::from_secs(1);

/// Identifies a connection while it lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConnectionId(pub u64);
impl std::fmt::Display for ConnectionId {
    /// Writes this id to `f`, returning a formatting error if it fails.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
/// The result of attempting an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Sent,
    Full,
    Closed,
}
/// A daemon's slow-reader policy.
#[derive(Debug)]
pub enum Overflow {
    Coalesce { bytes: usize },
    Disconnect,
}
/// The destination and importance of an outgoing frame.
#[derive(Debug)]
pub enum Kind<I> {
    Answer(I),
    Update(I),
    Progress,
}
/// A synchronous writer observation, before fallback or after success.
#[derive(Debug)]
pub enum Written<I> {
    UpdateBytes(usize),
    TooLarge(I),
}
/// How the connection stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    PeerGone,
    Stopping,
    WriterGone,
}
/// The protocol-specific frames and refusals of a daemon.
pub trait ServerWire: Send + Sync + 'static {
    type Id: Copy + Eq + Send + Sync + 'static;
    type Frame: Serialize + Send + Sync + 'static;
    type Outcome: Send + 'static;
    type Update;
    const OVERFLOW: Overflow;
    /// Makes the response under `id` with `outcome`.
    fn answer(id: Self::Id, outcome: Self::Outcome) -> Self::Frame;
    /// Makes the update on `id` carrying `value`.
    fn update(id: Self::Id, value: Self::Update) -> Self::Frame;
    /// Returns the destination of `frame`, distinguishing advisory progress.
    fn kind(frame: &Self::Frame) -> Kind<Self::Id>;
    /// Returns a small failure response for `id`.
    fn failed(id: Self::Id) -> Self::Frame;
    /// Returns the terminal subscription frame for `id`.
    fn ended(id: Self::Id) -> Self::Frame;
}
/// Starts requests in wire order and owns daemon-specific shutdown policy.
pub trait Requests: Send {
    type Frame: DeserializeOwned + Send;
    /// Starts `frame` in arrival order, adding work to `jobs`; false ends the connection.
    /// The pump drops this future when the connection ends while it waits, so
    /// work that must not be left half done runs on a task of its own.
    fn start(
        &mut self,
        frame: Self::Frame,
        jobs: &mut JoinSet<()>,
    ) -> impl Future<Output = bool> + Send;
    /// Finishes `jobs` and subscriptions for `reason`, returning whether queued replies should drain.
    fn finish(self, jobs: JoinSet<()>, reason: End) -> impl Future<Output = bool> + Send;
}
/// Why a hello could not be accepted.
#[derive(Debug)]
pub enum Refused<H> {
    Malformed,
    Version(H),
}
/// Why the bounded hello failed.
#[derive(Debug, thiserror::Error)]
pub enum GreetError {
    #[error("the hello timed out")]
    Timeout,
    #[error("the hello was refused")]
    Refused,
    #[error(transparent)]
    Frame(#[from] FrameError),
}
/// Reads a hello on `r`, validates `number` against `version` and writes to `w` within `wait`.
/// `welcome` registers a valid hello before its reply; `reject` maps refusals.
/// # Errors
/// Returns a timeout, refusal or framing error, dropping any registration on failure.
pub async fn greet<H: DeserializeOwned, A: Serialize, G>(
    r: &mut (impl AsyncRead + Unpin),
    w: &mut (impl AsyncWrite + Unpin),
    wait: Duration,
    version: u32,
    number: fn(&H) -> u32,
    welcome: impl FnOnce(H) -> (A, G),
    reject: impl FnOnce(Refused<H>) -> A,
) -> Result<G, GreetError> {
    tokio::time::timeout(wait, async {
        let hello = match frame::read_message::<H, _>(r).await {
            Ok(Some(hello)) if number(&hello) == version => hello,
            Ok(Some(hello)) => {
                frame::write_message(w, &reject(Refused::Version(hello))).await?;
                return Err(GreetError::Refused);
            }
            Err(FrameError::Malformed(_)) => {
                frame::write_message(w, &reject(Refused::Malformed)).await?;
                return Err(GreetError::Refused);
            }
            Ok(None) => return Err(GreetError::Refused),
            Err(error) => return Err(error.into()),
        };
        let (reply, guard) = welcome(hello);
        frame::write_message(w, &reply).await?;
        Ok(guard)
    })
    .await
    .map_err(|_| GreetError::Timeout)?
}
/// A spawned task whose lifetime belongs to its connection.
struct Owned(tokio::task::JoinHandle<()>);
impl Drop for Owned {
    /// Aborts the writer when its owner is cancelled.
    fn drop(&mut self) {
        self.0.abort();
    }
}
/// Serves `id` on `r` and `w` until `stopping` or loss, using `make` for dispatch and `report` for writes.
/// A stop wins over a loss that arrives with it, so the daemon's shutdown policy applies.
pub async fn serve<P: ServerWire, D: Requests>(
    r: impl AsyncRead + Unpin,
    w: impl AsyncWrite + Unpin + Send + 'static,
    id: ConnectionId,
    mut stopping: watch::Receiver<bool>,
    make: impl FnOnce(Outbox<P>) -> D,
    report: impl FnMut(Written<P::Id>) + Send + 'static,
) {
    let (tx, rx) = mpsc::channel(OUTBOX_CAPACITY);
    let outbox = Outbox::<P>::new(id, tx);
    let queue = outbox.queue.clone();
    let (closing, closed) = oneshot::channel();
    let mut writer = Owned(tokio::spawn(write_loop::<P>(
        w,
        rx,
        closed,
        outbox.clone(),
        report,
    )));
    let mut dispatch = make(outbox);
    let mut jobs = JoinSet::new();
    let incoming = read_loop(id, r, &mut dispatch, &mut jobs);
    let (ended, writer_ended) = tokio::select! {
        biased;
        _ = stopping.changed() => (End::Stopping, false),
        finished = &mut writer.0 => {
            if let Err(error) = finished {
                tracing::warn!(connection = %id, %error, "connection writer failed");
            }
            (End::WriterGone, true)
        },
        () = queue.overflow.notified() => {
            tracing::warn!(connection = %id, "a client fell too far behind; closing its connection");
            (End::WriterGone, false)
        },
        () = incoming => (End::PeerGone, false),
    };
    let mut writer_live = ended != End::WriterGone;
    if !writer_live && !writer_ended {
        writer.0.abort();
        let _ = (&mut writer.0).await;
    }
    let reason = if *stopping.borrow() {
        End::Stopping
    } else {
        ended
    };
    let finish = dispatch.finish(jobs, reason);
    tokio::pin!(finish);
    let drain = if writer_live {
        tokio::select! {
            drain = &mut finish => drain,
            finished = &mut writer.0 => {
                writer_live = false;
                if let Err(error) = finished {
                    tracing::warn!(connection = %id, %error, "connection writer failed during cleanup");
                }
                finish.await
            }
        }
    } else {
        finish.await
    };
    if drain && writer_live {
        let _ = closing.send(());
        let _ = tokio::time::timeout(DRAIN, &mut writer.0).await;
    }
}
/// Reads `r` without cancelling partial frames while `dispatch` starts work in `jobs`,
/// naming the connection `id` in what it logs.
async fn read_loop<D: Requests>(
    id: ConnectionId,
    mut r: impl AsyncRead + Unpin,
    dispatch: &mut D,
    jobs: &mut JoinSet<()>,
) {
    loop {
        let read = frame::read_message::<D::Frame, _>(&mut r);
        tokio::pin!(read);
        let frame = loop {
            tokio::select! {
                frame = &mut read, if jobs.len() < MAX_IN_FLIGHT => break frame,
                Some(result) = jobs.join_next(), if !jobs.is_empty() => {
                    if let Err(error) = result { tracing::warn!(connection = %id, %error, "a request failed"); }
                }
            }
        };
        match frame {
            Ok(Some(frame)) => {
                if !dispatch.start(frame, jobs).await {
                    return;
                }
            }
            Ok(None) => return,
            Err(error) => {
                tracing::debug!(connection = %id, %error, "unreadable client frame");
                return;
            }
        }
    }
}
/// Writes `rx` to `w`, closing admission when `closed` arrives and reporting via `report`.
async fn write_loop<P: ServerWire>(
    mut w: impl AsyncWrite + Unpin,
    mut rx: mpsc::Receiver<P::Frame>,
    mut closed: oneshot::Receiver<()>,
    outbox: Outbox<P>,
    mut report: impl FnMut(Written<P::Id>),
) {
    let mut body = Vec::new();
    let mut draining = false;
    loop {
        let next = tokio::select! {
            biased;
            _ = &mut closed, if !draining => { rx.close(); draining = true; continue; }
            frame = rx.recv() => frame,
        };
        let Some(frame) = next else {
            return;
        };
        body.clear();
        if let Err(error) = serde_json::to_writer(&mut body, &frame) {
            tracing::warn!(connection = %outbox.connection(), %error, "couldn't encode outgoing frame");
            return;
        }
        let update = matches!(P::kind(&frame), Kind::Update(_) | Kind::Progress);
        let result = frame::write_frame(&mut w, &body).await;
        if update {
            outbox.refund(body.len());
        }
        match result {
            Ok(()) => {
                if update {
                    report(Written::UpdateBytes(body.len() + 4));
                }
            }
            Err(FrameError::BadLength { .. }) => {
                let fallback = match P::kind(&frame) {
                    Kind::Answer(id) => {
                        report(Written::TooLarge(id));
                        P::failed(id)
                    }
                    Kind::Update(id) => {
                        report(Written::TooLarge(id));
                        P::ended(id)
                    }
                    Kind::Progress => continue,
                };
                if let Err(error) = frame::write_message(&mut w, &fallback).await {
                    tracing::debug!(connection = %outbox.connection(), %error, "couldn't write a frame failure; closing connection");
                    return;
                }
            }
            Err(error) => {
                tracing::debug!(connection = %outbox.connection(), %error, "client writer failed");
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
