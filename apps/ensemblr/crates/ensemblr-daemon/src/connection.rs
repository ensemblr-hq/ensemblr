//! One client's connection: the handshake, then each request answered
//! from its own task, `Status`, `Stop` and subscriptions here, the rest by
//! `ops::handle`, and every frame out through the connection's
//! `outbox::Outbox` (as Concierge's `connection.rs`).
//!
//! Subscribing and unsubscribing go through one lane per connection, in
//! the order they arrived, so an `Unsubscribe` can't overtake the
//! subscription it ends. A client that disconnects doesn't cancel what it
//! asked for: its requests finish, and their answers go nowhere.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ensemblr_core::WorkspaceId;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::fleet::MachineKey;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{
    AGENT_PROCESS, HANDSHAKE_TIMEOUT, Hello, HelloReply, NOT_A_CLIENT, PROTOCOL_MISMATCH,
};
use ensemblr_protocol::settings::{SettingsRequest, SettingsUpdate};
use ensemblr_protocol::{
    ClientFrame, DaemonStatus, Failure, FleetRequest, IntegrationsRequest, MemoryRequest, Outcome,
    PROTOCOL_VERSION, Request, RequestId, Response, TerminalRequest, Update,
};
use ensemblr_protocol::{MoveRequest, ReviewRequest};
use ensemblr_update::{
    App,
    daemon::{DesktopConnection, DesktopProcess},
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::config::Config;
use crate::live;
use crate::metrics::add;
use crate::ops;
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::review;
use crate::sessions;
use crate::settings_ops;
use crate::shared::Shared;
use crate::terminals;

/// How many subscription and unsubscription requests may wait in a connection's
/// serial lane. Past it, the daemon reads nothing more from that client until
/// one is answered.
const SUBSCRIPTION_CAPACITY: usize = 256;

/// How long the requests in flight get to finish when the daemon stops.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// What every connection reaches beyond its own socket.
#[derive(Debug, Clone)]
pub(crate) struct Server {
    /// The daemon's state.
    pub(crate) shared: Arc<Shared>,
    /// Set once a client asks the daemon to stop.
    pub(crate) stop: Arc<watch::Sender<bool>>,
    /// Set once the daemon shuts down.
    pub(crate) stopping: watch::Receiver<bool>,
}

/// Who is on the other end of a connection: a process of this user's on
/// the socket, or a Machine of the Fleet, whose key its handshake proved
/// (ADR 0192). The tag is for logs and for ending a removed Machine's
/// connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Peer {
    /// A client on the daemon's Unix socket.
    Local,
    /// A member of the Fleet.
    Fleet(MachineKey),
}

impl Peer {
    /// How long this peer's first handshake may take.
    const fn hello_wait(self, config: &Config) -> Duration {
        match self {
            Self::Local => HANDSHAKE_TIMEOUT,
            Self::Fleet(_) => config.fleet_hello_wait,
        }
    }
}

impl fmt::Display for Peer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local => f.write_str("local"),
            Self::Fleet(key) => write!(f, "fleet {}", key.fingerprint()),
        }
    }
}

/// Ends a connection's subscriptions when it is dropped, so a connection
/// that is aborted, as a removed Machine's is, leaves none behind.
struct Gone {
    shared: Arc<Shared>,
    connection: ConnectionId,
}

impl Drop for Gone {
    /// Withdraws the connection's watches.
    fn drop(&mut self) {
        live::disconnected(&self.shared, self.connection);
    }
}

/// The subscription lane's task and registration lifetime. A removed Machine's
/// connection stops the lane and withdraws any blocking open that finishes later.
struct Owned {
    task: tokio::task::JoinHandle<()>,
    active: Arc<AtomicBool>,
}

impl Owned {
    /// Ends registration lifetime before aborting this lane's async task.
    fn stop(&self) {
        self.active.store(false, Ordering::Release);
        self.task.abort();
    }
}
impl Drop for Owned {
    /// Stops this lane and marks any remaining blocking registration for withdrawal.
    fn drop(&mut self) {
        self.stop();
    }
}

/// Serves one client until it hangs up or the daemon stops. `reader` and
/// `writer` are its two halves: a Unix socket's, or a Fleet connection's
/// once its Noise handshake has passed. Nothing is read from them before
/// the client's `Hello`. The read future retains partial frames across loop
/// turns. On closing `connection`, the writer stops taking frames and drains
/// those already queued even if the hub still holds the outbox.
/// `peer_pid` is supplied by the local socket and is absent for Fleet peers.
pub(crate) async fn serve<R, W>(
    mut reader: R,
    mut writer: W,
    server: Server,
    connection: ConnectionId,
    (peer, peer_pid): (Peer, Option<i32>),
) where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let Server {
        shared,
        stop,
        stopping,
    } = server;
    let Ok(desktop) = greet(&mut reader, &mut writer, &shared, connection, peer).await else {
        return;
    };
    let requester = desktop
        .as_ref()
        .and(peer_pid)
        .and_then(DesktopProcess::capture);
    let report_shared = Arc::clone(&shared);
    ensemblr_socket::server::serve::<crate::outbox::Wire, _>(
        reader,
        writer,
        connection,
        stopping,
        |outbox| {
            let (lane, subscriptions) = subscription_lane(&shared, &outbox, peer);
            Dispatch {
                subscriptions,
                _gone: Gone {
                    shared: shared.clone(),
                    connection,
                },
                connected: watch::channel(()).0,
                shared,
                stop,
                outbox,
                lane,
                peer,
                requester,
            }
        },
        move |event| match event {
            ensemblr_socket::server::Written::UpdateBytes(bytes) => {
                add(&report_shared.metrics.frames_out, 1);
                add(&report_shared.metrics.bytes_out, bytes as u64);
            }
            ensemblr_socket::server::Written::TooLarge(id) => {
                live::unsubscribe(&report_shared, connection, id);
            }
        },
    )
    .await;
}

/// The daemon-specific arrival lane and shutdown rules for one connection.
///
/// `subscriptions` is declared ahead of `_gone` because fields drop in this
/// order: the lane stops registering before the connection's watches are
/// withdrawn. `connected` is never sent to: dropping it, with the rest, ends
/// what only its client waits for.
struct Dispatch {
    subscriptions: Owned,
    _gone: Gone,
    connected: watch::Sender<()>,
    shared: Arc<Shared>,
    stop: Arc<watch::Sender<bool>>,
    outbox: Outbox,
    lane: mpsc::Sender<(RequestId, Request)>,
    peer: Peer,
    requester: Option<DesktopProcess>,
}
impl ensemblr_socket::server::Requests for Dispatch {
    type Frame = ClientFrame;
    /// Starts `frame` in wire order in `jobs` or the serial lane; false closes a failed lane.
    async fn start(&mut self, frame: ClientFrame, jobs: &mut JoinSet<()>) -> bool {
        let ClientFrame { id, request } = frame;
        match request {
            request if is_subscription(&request) => {
                if self.lane.send((id, request)).await.is_err() {
                    tracing::error!(connection = %self.outbox.connection(), "subscription lane ended");
                    return false;
                }
            }
            request => {
                let ends_with_client = is_follow_up(&request);
                let job = answer(
                    self.shared.clone(),
                    self.outbox.clone(),
                    self.stop.clone(),
                    id,
                    (
                        self.peer,
                        self.requester,
                        note_asker(&self.shared, self.peer, request),
                    ),
                );
                if ends_with_client {
                    jobs.spawn(while_connected(self.connected.subscribe(), job));
                } else {
                    jobs.spawn(job);
                }
            }
        }
        true
    }
    /// Finishes `jobs` for `reason`, drains the serial lane and withdraws watches.
    async fn finish(mut self, mut jobs: JoinSet<()>, reason: ensemblr_socket::server::End) -> bool {
        if reason == ensemblr_socket::server::End::Stopping {
            let _elapsed = timeout(SHUTDOWN_GRACE, async {
                while jobs.join_next().await.is_some() {}
            })
            .await;
        } else {
            jobs.detach_all();
        }
        drop(self.lane);
        if reason == ensemblr_socket::server::End::WriterGone {
            self.subscriptions.stop();
        }
        let _ended = timeout(Duration::from_secs(1), &mut self.subscriptions.task).await;
        true
    }
}

/// Greets `peer` on `reader` and `writer`, logs `connection`, and returns its desktop guard if any.
async fn greet<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
    reader: &mut R,
    writer: &mut W,
    shared: &Shared,
    connection: ConnectionId,
    peer: Peer,
) -> Result<Option<DesktopConnection>, ()> {
    use ensemblr_socket::server::{Refused, greet as socket_greet};
    let accepted = socket_greet(
        reader,
        writer,
        peer.hello_wait(&shared.config),
        PROTOCOL_VERSION,
        |hello: &Hello| hello.protocol,
        |hello| {
            let welcome = HelloReply::Welcome {
                protocol: PROTOCOL_VERSION,
                daemon: env!("CARGO_PKG_VERSION").to_owned(),
            };
            let desktop =
                shared
                    .updates
                    .register_client(App::Ensemblr, &hello.client, peer == Peer::Local);
            (welcome, (hello.client, desktop))
        },
        |refused| HelloReply::Rejected {
            protocol: PROTOCOL_VERSION,
            reason: match refused {
                Refused::Malformed => NOT_A_CLIENT.to_owned(),
                Refused::Version(_) => PROTOCOL_MISMATCH.to_owned(),
            },
        },
    )
    .await;
    match accepted {
        Ok((client, desktop)) => {
            tracing::debug!(%connection, %peer, %client, "client connected");
            Ok(desktop)
        }
        Err(reason) => {
            tracing::info!(%connection, %peer, %reason, "turned a client away");
            Err(())
        }
    }
}

/// Serves a client of the daemon's own socket, after its environment is read
/// in this task: a process an agent started gets [`AGENT_PROCESS`] and
/// nothing else (ADR 0237).
///
/// # Arguments
///
/// * `stream` - The client's connection.
/// * `server` - What every connection reaches.
/// * `connection` - The connection's id.
/// * `pid` - The client's process, as the socket reported it.
pub(crate) async fn serve_local(
    stream: tokio::net::UnixStream,
    server: Server,
    connection: ConnectionId,
    pid: Option<i32>,
) {
    if let Some(agent) = crate::agent_mark::agent_of(&server.shared, pid).await {
        tracing::warn!(%connection, %agent, "turned away a process an agent started: agents use the control tools, not the socket");
        refuse_agent(stream).await;
        return;
    }
    let (reader, writer) = stream.into_split();
    serve(reader, writer, server, connection, (Peer::Local, pid)).await;
}

/// Reads the hello of a client an agent started, for at most
/// [`HANDSHAKE_TIMEOUT`], answers it with [`AGENT_PROCESS`] and closes
/// (ADR 0237), so the client can say why instead of seeing the socket hang up.
///
/// # Arguments
///
/// * `stream` - The client's connection to the daemon's socket.
async fn refuse_agent(mut stream: tokio::net::UnixStream) {
    let (mut reader, mut writer) = stream.split();
    let hello = timeout(HANDSHAKE_TIMEOUT, read_message::<Hello, _>(&mut reader)).await;
    if matches!(hello, Ok(Ok(Some(_)))) {
        reject(&mut writer, AGENT_PROCESS).await;
    }
}

async fn reject<W: AsyncWrite + Unpin>(writer: &mut W, reason: &str) {
    let rejected = HelloReply::Rejected {
        protocol: PROTOCOL_VERSION,
        reason: reason.to_owned(),
    };
    if let Err(error) = write_message(writer, &rejected).await {
        tracing::debug!(%error, "couldn't tell a client why it was turned away");
    }
}

/// Whether `request` only waits to tell its client of a change, for half a
/// minute at most: nothing is lost by ending it.
const fn is_follow_up(request: &Request) -> bool {
    matches!(
        request,
        Request::Integrations(IntegrationsRequest::ForgeIssues {
            force: false,
            seen: Some(_),
        })
    )
}

/// Runs `job` until it ends or the connection that `connected` belongs to is
/// gone.
async fn while_connected(mut connected: watch::Receiver<()>, job: impl Future<Output = ()>) {
    tokio::select! {
        () = job => {}
        _gone = connected.changed() => {}
    }
}

/// Whether `request` goes through the connection's subscription lane.
const fn is_subscription(request: &Request) -> bool {
    matches!(
        request,
        Request::SubscribeWorkspaces
            | Request::SubscribeWorkspace { .. }
            | Request::SubscribeSession { .. }
            | Request::Unsubscribe { .. }
            | Request::Terminal(TerminalRequest::Subscribe { .. })
    ) || matches!(request, Request::Review(review) if review.subscribes())
        || matches!(request, Request::Agent(agent) if agent.subscribes())
        || matches!(request, Request::Control(control) if control.subscribes())
        || matches!(request, Request::Integrations(request) if request.subscribes())
        || matches!(request, Request::Memory(MemoryRequest::Subscribe))
        || matches!(request, Request::Settings(request) if settings_ops::subscribes(request))
}

/// Notes, before the request is answered, that a Machine of the Fleet asks
/// for the Workspace it makes: every client is told of the Workspace before
/// the asker is answered, and the summary they get says who asked. A
/// Workspace the daemon would name itself is named here first, so the note
/// has an id to hold. A Move's arrival is a Workspace made for the asker
/// too. Anything asked on the socket is left alone.
fn note_asker(shared: &Shared, peer: Peer, request: Request) -> Request {
    if !matches!(peer, Peer::Fleet(_)) {
        return request;
    }
    match request {
        Request::CreateWorkspace(mut new) => {
            let id = *new
                .id
                .get_or_insert_with(|| WorkspaceId::from_uuid(uuid::Uuid::now_v7()));
            shared.state.asked_from_another_machine(id);
            Request::CreateWorkspace(new)
        }
        Request::Move(MoveRequest::Receive { manifest, project }) => {
            shared.state.asked_from_another_machine(manifest.workspace);
            Request::Move(MoveRequest::Receive { manifest, project })
        }
        request => request,
    }
}
/// Answers a request that isn't a subscription's. `Stop` is answered
/// before the daemon hears of it, so the client gets its `Done`.
/// Clone progress precedes its answer and may be dropped if the outbox fills.
/// Update requests carry the local desktop identity, if known. Uses `shared`
/// for daemon state, routes `request` under `peer` and `desktop` permissions,
/// sends the response under `id` through `outbox`, and signals `stop` after a
/// stop reply. Returns nothing.
async fn answer(
    shared: Arc<Shared>,
    outbox: Outbox,
    stop: Arc<watch::Sender<bool>>,
    id: RequestId,
    (peer, desktop, request): (Peer, Option<DesktopProcess>, Request),
) {
    let stops = matches!(request, Request::Stop);
    let answered = match request {
        Request::Fleet(
            FleetRequest::Exchange { .. }
            | FleetRequest::Give { .. }
            | FleetRequest::MemoryMarks { .. }
            | FleetRequest::MemoryRows { .. },
        ) if peer == Peer::Local => Err(Failure::Unsupported),
        Request::Fleet(request) if let Peer::Fleet(sender) = peer => {
            crate::fleet::requests::from_member(&shared, sender, request).await
        }
        Request::Updates(_) if peer != Peer::Local => Err(Failure::Unsupported),
        Request::Updates(request) => crate::updates::answer(&shared, request, desktop).await,
        Request::Settings(SettingsRequest::PatchConfig { changes })
            if peer != Peer::Local
                && changes
                    .iter()
                    .any(|change| change.id == SettingId::AutomaticUpdates) =>
        {
            Err(Failure::Unsupported)
        }
        Request::Status => Ok(Response::Status {
            status: status(&shared),
        }),
        Request::Stop => Ok(Response::Done),
        Request::CloneProject {
            repository,
            destination,
        } => {
            let subscriber = Subscriber::new(id, outbox.clone());
            let log = |line| {
                let _delivered =
                    subscriber.send(Update::Settings(SettingsUpdate::CloneProgress { line }));
            };
            crate::projects::clone(&shared, repository, destination, &log).await
        }
        Request::CloneHostedProject {
            host,
            repository,
            destination,
        } => {
            let subscriber = Subscriber::new(id, outbox.clone());
            let log = |line| {
                let _delivered =
                    subscriber.send(Update::Settings(SettingsUpdate::CloneProgress { line }));
            };
            crate::projects::clone_hosted(&shared, host, repository, destination, &log).await
        }
        Request::Review(
            request @ (ReviewRequest::SetChecksWant { .. } | ReviewRequest::AppVisibility { .. }),
        ) => review::connection_request(&shared, outbox.connection(), &request),
        request => ops::answer(&shared, request).await,
    };
    outbox.respond(id, outcome(answered)).await;
    if stops {
        tracing::info!("a client asked the daemon to stop");
        stop.send_replace(true);
    }
}

/// Starts a lane for `peer` and returns its request sender and task.
/// The task applies requests to `shared` in order and replies through `outbox`.
fn subscription_lane(
    shared: &Arc<Shared>,
    outbox: &Outbox,
    peer: Peer,
) -> (mpsc::Sender<(RequestId, Request)>, Owned) {
    let (lane, mut queued) = mpsc::channel(SUBSCRIPTION_CAPACITY);
    let shared = Arc::clone(shared);
    let outbox = outbox.clone();
    let active = Arc::new(AtomicBool::new(true));
    let running = active.clone();
    let task = tokio::spawn(async move {
        while let Some((id, request)) = queued.recv().await {
            let answered = subscription(&shared, &outbox, peer, id, request, running.clone()).await;
            outbox.respond(id, outcome(answered)).await;
        }
    });
    (lane, Owned { task, active })
}

/// Applies a subscription `request` from `peer` to `shared` and returns its
/// response or refusal. Uses `id` and `outbox` to route subsequent updates.
/// Opening a Workspace runs off the runtime; `active` withdraws registration after cancellation.
async fn subscription(
    shared: &Arc<Shared>,
    outbox: &Outbox,
    peer: Peer,
    id: RequestId,
    request: Request,
    active: Arc<AtomicBool>,
) -> Result<Response, Failure> {
    let subscriber = Subscriber::new(id, outbox.clone());
    match request {
        Request::SubscribeWorkspaces => {
            review::client_connected(shared);
            Ok(live::subscribe_workspaces(shared, subscriber))
        }
        Request::SubscribeWorkspace { workspace } => {
            let shared = Arc::clone(shared);
            let connection = outbox.connection();
            tokio::task::spawn_blocking(move || {
                let result = live::subscribe_workspace(&shared, workspace, subscriber);
                if !active.load(Ordering::Acquire) {
                    live::unsubscribe(&shared, connection, id);
                    return Err(Failure::Internal);
                }
                result
            })
            .await
            .unwrap_or_else(|error| {
                tracing::error!(%error, %workspace, "opening a Workspace failed");
                Err(Failure::Internal)
            })
        }
        Request::SubscribeSession { session } => sessions::subscribe(shared, session, subscriber),
        Request::Terminal(TerminalRequest::Subscribe {
            terminal,
            size,
            cell,
            palette,
        }) => terminals::subscribe(shared, terminal, size, cell, palette, subscriber),
        Request::Review(request) => review::subscribe(shared, request, subscriber).await,
        Request::Settings(request) => settings_ops::subscribe(shared, &request, subscriber),
        Request::Agent(request) => crate::agent::subscribe(shared, &request, subscriber),
        Request::Control(request) => {
            crate::control::subscribe(shared, &request, subscriber, peer == Peer::Local)
        }
        Request::Integrations(request) => {
            crate::integrations::subscribe(shared, &request, subscriber)
        }
        Request::Memory(MemoryRequest::Subscribe) => {
            crate::memory::feed::subscribe(shared, subscriber)
        }
        Request::Unsubscribe { subscription } => {
            if live::unsubscribe(shared, outbox.connection(), subscription) {
                Ok(Response::Done)
            } else {
                Err(Failure::UnknownSubscription)
            }
        }
        _ => Err(Failure::Unsupported),
    }
}

/// What `Status` answers.
fn status(shared: &Shared) -> DaemonStatus {
    let facts = crate::environment::facts(shared);
    DaemonStatus {
        product: shared.config.product,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        pid: std::process::id(),
        places: crate::root::places(shared),
        environment: facts.environment,
        machine: facts.machine,
        home: facts.home,
        addresses: facts.addresses,
    }
}

fn outcome(answered: Result<Response, Failure>) -> Outcome {
    match answered {
        Ok(response) => Outcome::Ok(response),
        Err(failure) => Outcome::Err(failure),
    }
}

#[cfg(test)]
mod tests;
