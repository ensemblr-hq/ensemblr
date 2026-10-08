//! One client's connection: the handshake, its requests and the updates
//! its subscriptions push.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use concierge_core::TaskId;
use concierge_protocol::frame::{FrameError, read_message, write_message};
use concierge_protocol::handshake::{HANDSHAKE_TIMEOUT, Hello, HelloReply};
use concierge_protocol::{
    ClientFrame, Failure, FailureKind, Outcome, PROTOCOL_VERSION, Request, RequestId, Response,
    ServerFrame, Update,
};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{Notify, mpsc, watch};
use tokio::time::timeout;

use crate::registry::Registry;

/// How many frames may wait for a slow client before the daemon gives up
/// on it. A client that falls this far behind is disconnected; when it
/// reconnects it reads the history and picks up from there.
const OUTBOX_CAPACITY: usize = 4096;

/// Identifies a connection while it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ConnectionId(pub(crate) u64);

impl fmt::Display for ConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// Frames on their way to one client. Cheap to clone; every subscription
/// holds one.
#[derive(Debug, Clone)]
pub(crate) struct Outbox {
    connection: ConnectionId,
    frames: mpsc::Sender<ServerFrame>,
    /// Woken when the client falls too far behind.
    overflow: Arc<Notify>,
}

impl Outbox {
    /// Queues a response, waiting for room if the client is slow.
    async fn respond(&self, id: RequestId, outcome: Outcome) {
        // A closed outbox means the client has gone; nobody waits for it.
        let _gone = self
            .frames
            .send(ServerFrame::Response { id, outcome })
            .await;
    }
}

/// One subscription: where its updates go.
#[derive(Debug, Clone)]
pub(crate) struct Subscriber {
    subscription: RequestId,
    outbox: Outbox,
}

impl Subscriber {
    pub(crate) const fn new(subscription: RequestId, outbox: Outbox) -> Self {
        Self {
            subscription,
            outbox,
        }
    }

    /// Queues `update` without waiting. Returns `false` when the
    /// subscription is over: its client hung up, or fell so far behind that
    /// its connection is being closed.
    pub(crate) fn send(&self, update: Update) -> bool {
        let frame = ServerFrame::Update {
            subscription: self.subscription,
            update,
        };
        match self.outbox.frames.try_send(frame) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.outbox.overflow.notify_one();
                false
            }
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        }
    }

    /// Whether its client has hung up.
    pub(crate) fn is_closed(&self) -> bool {
        self.outbox.frames.is_closed()
    }

    /// Whether this is `subscription` on `connection`.
    pub(crate) fn is(&self, connection: ConnectionId, subscription: RequestId) -> bool {
        self.outbox.connection == connection && self.subscription == subscription
    }
}

/// Serves one client until it hangs up, falls too far behind, or the
/// daemon stops.
pub(crate) async fn serve(
    stream: UnixStream,
    registry: Arc<Registry>,
    connection: ConnectionId,
    mut shutdown: watch::Receiver<bool>,
) {
    let (mut reader, mut writer) = stream.into_split();
    match timeout(HANDSHAKE_TIMEOUT, handshake(&mut reader, &mut writer)).await {
        Ok(Ok(client)) => tracing::debug!(%connection, %client, "client connected"),
        Ok(Err(reason)) => {
            tracing::info!(%connection, %reason, "turned a client away");
            return;
        }
        Err(_) => {
            tracing::info!(%connection, "a client didn't finish the handshake in time");
            return;
        }
    }

    let (frames, outgoing) = mpsc::channel(OUTBOX_CAPACITY);
    let overflow = Arc::new(Notify::new());
    let outbox = Outbox {
        connection,
        frames,
        overflow: Arc::clone(&overflow),
    };
    let sender = tokio::spawn(send_frames(writer, outgoing));
    let mut client = Client {
        registry,
        outbox,
        subscriptions: HashMap::new(),
    };
    loop {
        tokio::select! {
            frame = read_message::<ClientFrame, _>(&mut reader) => match frame {
                Ok(Some(frame)) => client.handle(frame).await,
                Ok(None) => break,
                Err(error) => {
                    tracing::info!(%connection, %error, "closing a connection that sent something unreadable");
                    break;
                }
            },
            () = overflow.notified() => {
                tracing::warn!(%connection, "a client fell too far behind; closing its connection");
                break;
            }
            _ = shutdown.changed() => break,
        }
    }
    client.unsubscribe_all().await;
    // Subscriptions still hold the outbox, so the sender won't see it close
    // by itself.
    sender.abort();
    tracing::debug!(%connection, "client disconnected");
}

/// Reads the client's hello and answers it. Returns who the client says it
/// is, or why it was turned away.
async fn handshake(
    reader: &mut OwnedReadHalf,
    writer: &mut OwnedWriteHalf,
) -> Result<String, String> {
    let hello: Hello = match read_message(reader).await {
        Ok(Some(hello)) => hello,
        Ok(None) => return Err("it hung up before saying hello".to_owned()),
        Err(FrameError::Malformed(error)) => {
            let reason = "That isn't a Concierge client's hello.".to_owned();
            reject(writer, reason).await;
            return Err(format!("its hello didn't read: {error}"));
        }
        Err(error) => return Err(error.to_string()),
    };
    if hello.protocol != PROTOCOL_VERSION {
        let reason = format!(
            "This Concierge daemon speaks protocol version {PROTOCOL_VERSION}, and {} speaks \
             version {}. Update whichever is older, then restart the daemon.",
            hello.client, hello.protocol
        );
        reject(writer, reason.clone()).await;
        return Err(reason);
    }
    let welcome = HelloReply::Welcome {
        protocol: PROTOCOL_VERSION,
        daemon: env!("CARGO_PKG_VERSION").to_owned(),
    };
    write_message(writer, &welcome)
        .await
        .map_err(|error| error.to_string())?;
    Ok(hello.client)
}

async fn reject(writer: &mut OwnedWriteHalf, reason: String) {
    let rejected = HelloReply::Rejected {
        protocol: PROTOCOL_VERSION,
        reason,
    };
    if let Err(error) = write_message(writer, &rejected).await {
        tracing::debug!(%error, "couldn't tell a client why it was turned away");
    }
}

async fn send_frames(mut writer: OwnedWriteHalf, mut outgoing: mpsc::Receiver<ServerFrame>) {
    while let Some(frame) = outgoing.recv().await {
        if let Err(error) = write_message(&mut writer, &frame).await {
            tracing::debug!(%error, "couldn't write to a client");
            break;
        }
    }
}

/// A connected client and the subscriptions it holds.
struct Client {
    registry: Arc<Registry>,
    outbox: Outbox,
    /// Each subscription's Task, or `None` for the Task list.
    subscriptions: HashMap<RequestId, Option<TaskId>>,
}

impl Client {
    async fn handle(&mut self, frame: ClientFrame) {
        let ClientFrame { id, request } = frame;
        let outcome = match self.dispatch(id, request).await {
            Ok(response) => Outcome::Ok(response),
            Err(failure) => Outcome::Err(failure),
        };
        self.outbox.respond(id, outcome).await;
    }

    async fn dispatch(&mut self, id: RequestId, request: Request) -> Result<Response, Failure> {
        match request {
            Request::SubscribeTask { task } => {
                self.check_new(id)?;
                let subscriber = Subscriber::new(id, self.outbox.clone());
                let state = self
                    .registry
                    .task(task)
                    .await?
                    .subscribe(subscriber)
                    .await?;
                self.subscriptions.insert(id, Some(task));
                Ok(Response::TaskSubscribed { state })
            }
            Request::SubscribeTaskList => {
                self.check_new(id)?;
                let subscriber = Subscriber::new(id, self.outbox.clone());
                let tasks = self.registry.subscribe_list(subscriber).await?;
                self.subscriptions.insert(id, None);
                Ok(Response::TaskListSubscribed { tasks })
            }
            Request::Unsubscribe { subscription } => {
                let watched = self.subscriptions.remove(&subscription).ok_or_else(|| {
                    Failure::new(
                        FailureKind::UnknownSubscription,
                        format!("This connection has no subscription {subscription}."),
                    )
                })?;
                self.unsubscribe(subscription, watched).await;
                Ok(Response::Done)
            }
            other => answer(&self.registry, other).await,
        }
    }

    fn check_new(&self, id: RequestId) -> Result<(), Failure> {
        if self.subscriptions.contains_key(&id) {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                format!("Request id {id} is already in use on this connection."),
            ));
        }
        Ok(())
    }

    async fn unsubscribe(&self, subscription: RequestId, watched: Option<TaskId>) {
        let connection = self.outbox.connection;
        match watched {
            Some(task) => {
                if let Ok(handle) = self.registry.task(task).await {
                    handle.unsubscribe(connection, subscription);
                }
            }
            None => self.registry.unsubscribe_list(connection, subscription),
        }
    }

    async fn unsubscribe_all(&mut self) {
        for (subscription, watched) in std::mem::take(&mut self.subscriptions) {
            self.unsubscribe(subscription, watched).await;
        }
    }
}

/// Answers a request that doesn't touch the connection's subscriptions.
async fn answer(registry: &Registry, request: Request) -> Result<Response, Failure> {
    match request {
        Request::ListTasks { archived } => Ok(Response::Tasks {
            tasks: registry.list(archived).await?,
        }),
        Request::CreateTask { approval_mode } => Ok(Response::Task {
            task: registry.create(approval_mode).await?,
        }),
        Request::History {
            task,
            before,
            limit,
        } => Ok(Response::History {
            page: registry.history(task, before, limit).await?,
        }),
        command => {
            act(registry, command).await?;
            Ok(Response::Done)
        }
    }
}

/// Carries out a request that tells one Task to do something.
async fn act(registry: &Registry, request: Request) -> Result<(), Failure> {
    match request {
        Request::SendMessage { task, text } => registry.task(task).await?.send(text).await,
        Request::Interrupt { task } => registry.task(task).await?.interrupt().await,
        Request::AnswerPermission {
            task,
            request,
            answer,
        } => registry.task(task).await?.answer(request, answer).await,
        Request::SetApprovalMode {
            task,
            approval_mode,
        } => {
            registry
                .task(task)
                .await?
                .set_approval_mode(approval_mode)
                .await
        }
        Request::Archive { task } => registry.task(task).await?.archive().await,
        Request::Unarchive { task } => registry.task(task).await?.unarchive().await,
        other => Err(Failure::new(
            FailureKind::Internal,
            format!("The daemon routed {other:?} to the wrong place."),
        )),
    }
}
