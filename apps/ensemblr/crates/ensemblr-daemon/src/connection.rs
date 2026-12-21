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
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::WorkspaceId;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::fleet::MachineKey;
use ensemblr_protocol::frame::{FrameError, read_message, write_frame, write_message};
use ensemblr_protocol::handshake::{
    AGENT_PROCESS, HANDSHAKE_TIMEOUT, Hello, HelloReply, NOT_A_CLIENT, PROTOCOL_MISMATCH,
};
use ensemblr_protocol::settings::{SettingsRequest, SettingsUpdate};
use ensemblr_protocol::{
    ClientFrame, DaemonStatus, Failure, FleetRequest, Outcome, PROTOCOL_VERSION, Request,
    RequestId, Response, ServerFrame, TerminalRequest, Update,
};
use ensemblr_protocol::{MoveRequest, ReviewRequest};
use ensemblr_update::{
    App,
    daemon::{DesktopConnection, DesktopProcess},
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::live;
use crate::metrics::{Metrics, add};
use crate::ops;
use crate::outbox::{Backlog, ConnectionId, Outbox, Subscriber};
use crate::review;
use crate::sessions;
use crate::settings_ops;
use crate::shared::Shared;
use crate::terminals;

/// How many frames may wait for a slow client, as Concierge's. Responses
/// wait for room; updates are coalesced by the hub instead (ADR 0108).
const OUTBOX_CAPACITY: usize = 4096;

/// How many requests one client may have waiting for an answer. Past it,
/// the daemon reads nothing more from it until one is answered.
const MAX_IN_FLIGHT: usize = 256;

/// How long the requests in flight get to finish when the daemon stops.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// How long a closing connection gets to write what was queued for it.
const DRAIN: Duration = Duration::from_secs(1);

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
    const fn hello_wait(self) -> Duration {
        match self {
            Self::Local => HANDSHAKE_TIMEOUT,
            Self::Fleet(_) => crate::fleet::HELLO_WAIT,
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
    done: bool,
}

impl Gone {
    /// Ends them now, once.
    fn now(&mut self) {
        if !self.done {
            self.done = true;
            live::disconnected(&self.shared, self.connection);
            crate::cutover::disconnected(&self.shared, self.connection);
        }
    }
}

impl Drop for Gone {
    fn drop(&mut self) {
        self.now();
    }
}

/// A connection's own task, aborted when dropped: a removed Machine's
/// connection, whose `serve` is aborted, stops writing at once, even in the
/// middle of a frame, and opens no subscription after (ADR 0192).
struct Owned(tokio::task::JoinHandle<()>);

impl Drop for Owned {
    fn drop(&mut self) {
        self.0.abort();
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
        mut stopping,
    } = server;
    let Ok(desktop) = greet(&mut reader, &mut writer, &shared, connection, peer).await else {
        return;
    };
    let desktop_pid = desktop.as_ref().and(peer_pid);
    let requester = desktop_pid.and_then(DesktopProcess::capture);
    let mut gone = Gone {
        shared: Arc::clone(&shared),
        connection,
        done: false,
    };

    let (frames, outgoing) = mpsc::channel(OUTBOX_CAPACITY);
    let outbox = Outbox::new(connection, frames);
    let (closing, closed) = oneshot::channel();
    let mut sender = Owned(tokio::spawn(send_frames(
        writer,
        outgoing,
        closed,
        Arc::clone(&shared),
        outbox.backlog(),
    )));
    let (lane, mut subscriptions) = subscription_lane(&shared, &outbox, peer);
    let mut requests = JoinSet::new();
    let mut read = pin!(read_frame(reader));
    loop {
        tokio::select! {
            (reader, frame) = &mut read, if requests.len() < MAX_IN_FLIGHT => {
                match frame {
                    Ok(Some(ClientFrame { id, request: Request::Cutover(
                        action @ (ensemblr_protocol::CutoverRequest::Claim | ensemblr_protocol::CutoverRequest::Acknowledge { .. })
                    ) })) => {
                        let answer = if peer == Peer::Local {
                            crate::cutover::claim(&shared, connection, action)
                        } else {
                            Err(Failure::Unsupported)
                        };
                        outbox.respond(id, outcome(answer)).await;
                    }
                    Ok(Some(ClientFrame { id, request })) if is_subscription(&request) => {
                        if lane.send((id, request)).await.is_err() {
                            break;
                        }
                    }
                    Ok(Some(ClientFrame { id, request })) => {
                        requests.spawn(answer(
                            Arc::clone(&shared),
                            outbox.clone(),
                            Arc::clone(&stop),
                            id,
                            (peer, requester, note_asker(&shared, peer, request)),
                        ));
                    }
                    Ok(None) => break,
                    Err(error) => {
                        tracing::info!(%connection, %error, "closing a connection that sent something unreadable");
                        break;
                    }
                }
                read.set(read_frame(reader));
            }
            Some(finished) = requests.join_next(), if !requests.is_empty() => {
                if let Err(error) = finished
                    && error.is_panic()
                {
                    tracing::error!(%connection, %error, "a request failed");
                }
            }
            _ = stopping.changed() => break,
        }
    }
    if *stopping.borrow() {
        let finish = async { while requests.join_next().await.is_some() {} };
        if timeout(SHUTDOWN_GRACE, finish).await.is_err() {
            tracing::warn!(%connection, "stopping requests that didn't finish in time");
        }
    } else {
        requests.detach_all();
    }
    drop(lane);
    if let Err(error) = (&mut subscriptions.0).await {
        tracing::error!(%connection, %error, "a subscription request failed");
    }
    gone.now();
    drop(outbox);
    let _gone = closing.send(());
    if let Err(error) = (&mut sender.0).await {
        tracing::error!(%connection, %error, "a connection's writer failed");
    }
    tracing::debug!(%connection, %peer, "client disconnected");
}

/// Reads the next frame, handing the reader back with it.
async fn read_frame<R: AsyncRead + Unpin>(
    mut reader: R,
) -> (R, Result<Option<ClientFrame>, FrameError>) {
    let frame = read_message(&mut reader).await;
    (reader, frame)
}

/// Greets `peer` on `reader` and `writer`, logs `connection`, and returns its desktop guard if any.
async fn greet<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
    reader: &mut R,
    writer: &mut W,
    shared: &Shared,
    connection: ConnectionId,
    peer: Peer,
) -> Result<Option<DesktopConnection>, ()> {
    match timeout(peer.hello_wait(), handshake(reader, writer, shared, peer)).await {
        Ok(Ok((client, desktop))) => {
            tracing::debug!(%connection, %peer, %client, "client connected");
            Ok(desktop)
        }
        Ok(Err(reason)) => {
            tracing::info!(%connection, %peer, %reason, "turned a client away");
            Err(())
        }
        Err(_) => {
            tracing::info!(%connection, %peer, "a client didn't finish the handshake in time");
            Err(())
        }
    }
}

/// Answers `reader`'s hello on `writer`, including the cutover hint for a local
/// `peer` if offered. Returns the client name and its guard registered with `shared`.
async fn handshake<R, W>(
    reader: &mut R,
    writer: &mut W,
    shared: &Shared,
    peer: Peer,
) -> Result<(String, Option<DesktopConnection>), String>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let hello: Hello = match read_message(reader).await {
        Ok(Some(hello)) => hello,
        Ok(None) => return Err("it hung up before saying hello".to_owned()),
        Err(FrameError::Malformed(error)) => {
            reject(writer, NOT_A_CLIENT).await;
            return Err(format!("its hello didn't read: {error}"));
        }
        Err(error) => return Err(error.to_string()),
    };
    if hello.protocol != PROTOCOL_VERSION {
        reject(writer, PROTOCOL_MISMATCH).await;
        return Err(format!(
            "{} speaks protocol version {}, this daemon {PROTOCOL_VERSION}",
            hello.client, hello.protocol
        ));
    }
    let welcome = HelloReply::Welcome {
        protocol: PROTOCOL_VERSION,
        daemon: env!("CARGO_PKG_VERSION").to_owned(),
        cutover_review_pending: peer == Peer::Local
            && hello.offer_cutover_review
            && crate::cutover::offer(shared).is_some(),
    };
    let desktop = shared
        .updates
        .register_client(App::Ensemblr, &hello.client, peer == Peer::Local);
    write_message(writer, &welcome)
        .await
        .map_err(|error| error.to_string())?;
    Ok((hello.client, desktop))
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

/// Writes queued frames until the connection closes, then what was still
/// queued, for at most [`DRAIN`]: a `Stop`'s `Done`, say. Counts the
/// update frames in `shared`'s metrics and gives their bytes back to
/// `backlog`.
async fn send_frames<W: AsyncWrite + Unpin>(
    mut writer: W,
    mut outgoing: mpsc::Receiver<ServerFrame>,
    closing: oneshot::Receiver<()>,
    shared: Arc<Shared>,
    backlog: Backlog,
) {
    let sent = &Sent {
        metrics: &shared.metrics,
        backlog: &backlog,
    };
    let mut closing = pin!(closing);
    loop {
        tokio::select! {
            biased;
            frame = outgoing.recv() => match frame {
                Some(frame) => {
                    if !write(&mut writer, &frame, sent).await {
                        return;
                    }
                }
                None => return,
            },
            _ = &mut closing => break,
        }
    }
    outgoing.close();
    let drain = async {
        while let Some(frame) = outgoing.recv().await {
            if !write(&mut writer, &frame, sent).await {
                return;
            }
        }
    };
    if timeout(DRAIN, drain).await.is_err() {
        tracing::debug!("a closing client didn't read what was left for it");
    }
}

/// Where a written update is counted.
struct Sent<'a> {
    metrics: &'a Metrics,
    backlog: &'a Backlog,
}

/// Writes one frame; whether the client is still there.
async fn write<W: AsyncWrite + Unpin>(
    writer: &mut W,
    frame: &ServerFrame,
    sent: &Sent<'_>,
) -> bool {
    let body = match serde_json::to_vec(frame) {
        Ok(body) => body,
        Err(error) => {
            tracing::error!(%error, "couldn't encode a frame; closing the connection");
            return false;
        }
    };
    let update = matches!(frame, ServerFrame::Update { .. });
    let written = write_frame(writer, &body).await;
    if update {
        sent.backlog.written(body.len());
    }
    match written {
        Ok(()) => {
            if update {
                add(&sent.metrics.frames_out, 1);
                // The body and its 4-byte length.
                add(&sent.metrics.bytes_out, body.len() as u64 + 4);
            }
            true
        }
        // Nothing of it went out: drop this one frame, keep the connection.
        Err(FrameError::BadLength { length }) => {
            let kind = if update { "update" } else { "response" };
            tracing::warn!(
                kind,
                bytes = length,
                "a frame is too big to send; dropping it"
            );
            match frame {
                // Its caller still waits for an answer.
                ServerFrame::Response { id, .. } => {
                    let failed = ServerFrame::Response {
                        id: *id,
                        outcome: Outcome::Err(Failure::Internal),
                    };
                    write_message(writer, &failed).await.is_ok()
                }
                ServerFrame::Update { .. } => true,
            }
        }
        Err(error) => {
            tracing::debug!(%error, "couldn't write to a client; closing its connection");
            false
        }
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
        Request::Fleet(FleetRequest::Exchange { .. } | FleetRequest::Give { .. })
            if peer == Peer::Local =>
        {
            Err(Failure::Unsupported)
        }
        Request::Fleet(request) if matches!(peer, Peer::Fleet(_)) => {
            let Peer::Fleet(sender) = peer else {
                unreachable!()
            };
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
            request @ (ReviewRequest::SetChecksWant { .. }
            | ReviewRequest::AppVisibility { .. }
            | ReviewRequest::AppFocused { .. }),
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
    let (lane, mut queued) = mpsc::channel(MAX_IN_FLIGHT);
    let shared = Arc::clone(shared);
    let outbox = outbox.clone();
    let task = tokio::spawn(async move {
        while let Some((id, request)) = queued.recv().await {
            let answered = subscription(&shared, &outbox, peer, id, request).await;
            outbox.respond(id, outcome(answered)).await;
        }
    });
    (lane, Owned(task))
}

/// Applies a subscription `request` from `peer` to `shared` and returns its
/// response or refusal. Uses `id` and `outbox` to route subsequent updates.
/// Opening a Workspace can walk its tree, so it runs off the runtime's workers.
async fn subscription(
    shared: &Arc<Shared>,
    outbox: &Outbox,
    peer: Peer,
    id: RequestId,
    request: Request,
) -> Result<Response, Failure> {
    let subscriber = Subscriber::new(id, outbox.clone());
    match request {
        Request::SubscribeWorkspaces => {
            review::client_connected(shared);
            Ok(live::subscribe_workspaces(shared, subscriber))
        }
        Request::SubscribeWorkspace { workspace } => {
            let shared = Arc::clone(shared);
            tokio::task::spawn_blocking(move || {
                live::subscribe_workspace(&shared, workspace, subscriber)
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
mod tests {
    use ensemblr_protocol::frame::MAX_FRAME;
    use ensemblr_protocol::{FileChange, FileStatus};

    use ensemblr_core::paths::Places;
    use ensemblr_core::session::HarnessId;
    use ensemblr_core::{BranchName, EnvironmentId, MoveId, ProjectId, WorkspaceName};
    use ensemblr_protocol::{BlobHash, MoveManifest, NewWorkspace, SourceRequest};

    use super::*;
    use crate::config::Config;
    use crate::hub::tests::{detail, workspace_id};

    fn shared() -> (Arc<Shared>, tempfile::TempDir) {
        let top = tempfile::tempdir().unwrap();
        let config = Config {
            harnesses: false,
            ..Config::new(Places::under(&top.path().join("dirs")))
        };
        (Shared::open(config).unwrap(), top)
    }

    fn fleet_peer() -> Peer {
        let secret = ensemblr_fleet::MachineSecret::generate().unwrap();
        Peer::Fleet(secret.public())
    }

    fn new_workspace(id: Option<WorkspaceId>) -> NewWorkspace {
        NewWorkspace {
            id,
            project: ProjectId::from_uuid(uuid::Uuid::now_v7()),
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        }
    }

    #[tokio::test]
    async fn a_fleet_peers_new_workspace_is_noted_under_the_id_it_will_have() {
        let (shared, _top) = shared();
        let picked = workspace_id(7);
        // The id the asker picked is kept; one it didn't is picked here.
        let kept = note_asker(
            &shared,
            fleet_peer(),
            Request::CreateWorkspace(new_workspace(Some(picked))),
        );
        assert!(matches!(&kept, Request::CreateWorkspace(new) if new.id == Some(picked)));
        assert!(shared.state.was_asked_from_another_machine(picked));
        let Request::CreateWorkspace(named) = note_asker(
            &shared,
            fleet_peer(),
            Request::CreateWorkspace(new_workspace(None)),
        ) else {
            panic!("the request changed kind");
        };
        let id = named.id.expect("an id was picked");
        assert!(shared.state.was_asked_from_another_machine(id));
    }

    #[tokio::test]
    async fn a_move_arriving_from_a_fleet_peer_is_noted() {
        let (shared, _top) = shared();
        let manifest = MoveManifest {
            mv: MoveId::from_uuid(uuid::Uuid::now_v7()),
            workspace: workspace_id(8),
            from: EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
            from_machine: "source".to_owned(),
            name: WorkspaceName::new("Moving").unwrap(),
            branch: BranchName::new("feature").unwrap(),
            origin: "example.com/a/b".to_owned(),
            origin_url: "https://example.com/a/b.git".to_owned(),
            harnesses: vec![HarnessId::Fake],
            sessions: 1,
            size: 10,
            hash: BlobHash("00".repeat(32)),
            skipped: Vec::new(),
        };
        let project = ProjectId::from_uuid(uuid::Uuid::now_v7());
        let receive = Request::Move(MoveRequest::Receive {
            manifest: Box::new(manifest),
            project,
        });
        note_asker(&shared, fleet_peer(), receive);
        assert!(shared.state.was_asked_from_another_machine(workspace_id(8)));
    }

    #[tokio::test]
    async fn a_request_on_the_socket_is_not_noted() {
        let (shared, _top) = shared();
        let picked = workspace_id(9);
        let request = Request::CreateWorkspace(new_workspace(Some(picked)));
        let unchanged = note_asker(&shared, Peer::Local, request);
        assert!(matches!(&unchanged, Request::CreateWorkspace(new) if new.id == Some(picked)));
        assert!(!shared.state.was_asked_from_another_machine(picked));
        let Request::CreateWorkspace(local) = note_asker(
            &shared,
            Peer::Local,
            Request::CreateWorkspace(new_workspace(None)),
        ) else {
            panic!("the request changed kind");
        };
        assert_eq!(local.id, None, "the daemon picks it, as before");
    }

    fn too_big_detail() -> ensemblr_protocol::WorkspaceDetail {
        let mut big = detail(workspace_id(1), "bach");
        big.files.push(FileChange {
            path: "x".repeat(MAX_FRAME as usize + 1),
            status: FileStatus::Modified,
            lines: None,
        });
        big
    }

    fn too_big_update() -> ServerFrame {
        ServerFrame::Update {
            subscription: RequestId(1),
            update: Update::Detail {
                detail: Box::new(too_big_detail()),
            },
        }
    }

    #[tokio::test]
    async fn a_frame_too_big_to_send_is_dropped_and_the_connection_goes_on() {
        let (mut writer, mut client) = tokio::io::duplex(1 << 16);
        let (frames, _kept) = mpsc::channel(1);
        let outbox = Outbox::new(ConnectionId(1), frames);
        let metrics = Metrics::default();
        let backlog = outbox.backlog();
        let sent = Sent {
            metrics: &metrics,
            backlog: &backlog,
        };
        let small = ServerFrame::Response {
            id: RequestId(3),
            outcome: Outcome::Ok(Response::Done),
        };

        assert!(write(&mut writer, &too_big_update(), &sent).await);
        assert!(write(&mut writer, &small, &sent).await);
        let big_answer = ServerFrame::Response {
            id: RequestId(2),
            outcome: Outcome::Ok(Response::WorkspaceSubscribed {
                detail: Box::new(too_big_detail()),
            }),
        };
        assert!(write(&mut writer, &big_answer, &sent).await);
        assert!(write(&mut writer, &small, &sent).await);

        let first: ServerFrame = read_message(&mut client).await.unwrap().unwrap();
        let failed: ServerFrame = read_message(&mut client).await.unwrap().unwrap();
        let last: ServerFrame = read_message(&mut client).await.unwrap().unwrap();
        assert!(matches!(
            first,
            ServerFrame::Response {
                id: RequestId(3),
                ..
            }
        ));
        assert!(matches!(
            failed,
            ServerFrame::Response {
                id: RequestId(2),
                outcome: Outcome::Err(Failure::Internal)
            }
        ));
        assert!(matches!(
            last,
            ServerFrame::Response {
                id: RequestId(3),
                ..
            }
        ));
    }

    /// Aborting a connection closes its writer even if a full pipe stalls a frame.
    #[tokio::test]
    async fn an_aborted_connections_writer_stops_mid_write() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let (shared, _top) = shared();
        let (stop, stopping) = watch::channel(false);
        let server = Server {
            shared,
            stop: Arc::new(stop),
            stopping,
        };
        let (reader, mut requests) = tokio::io::duplex(1 << 16);
        let (writer, mut answers) = tokio::io::duplex(8);
        let serving = tokio::spawn(serve(
            reader,
            writer,
            server,
            ConnectionId(1),
            (Peer::Local, None),
        ));
        let hello = Hello {
            protocol: PROTOCOL_VERSION,
            client: "test".to_owned(),
            offer_cutover_review: false,
        };
        write_message(&mut requests, &hello).await.unwrap();
        let _welcome: HelloReply = read_message(&mut answers).await.unwrap().unwrap();
        let status = ClientFrame {
            id: RequestId(1),
            request: Request::Status,
        };
        write_message(&mut requests, &status).await.unwrap();
        let mut length = [0; 4];
        answers.read_exact(&mut length).await.unwrap();

        serving.abort();

        let gone = async { while answers.write_all(&[0]).await.is_ok() {} };
        assert!(timeout(Duration::from_secs(5), gone).await.is_ok());
    }
}
