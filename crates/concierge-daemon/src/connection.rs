//! One client's connection: the handshake, its requests and the updates
//! its subscriptions push.

use std::collections::HashMap;
use std::fmt;
use std::future::{Future, ready};
use std::mem;
use std::path::PathBuf;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::account;
use crate::connectors;
use crate::diagnostics;
use crate::files;
use crate::folder;
use crate::network;
use crate::options;
use crate::peer;
use crate::registry::Registry;
use crate::remembered::{self, Choice};
use crate::restart::PendingRestart;
use crate::storage;
use crate::task::{Pending, TaskHandle, attachments, record};
use order::Line;

mod order;

/// How many frames may wait for a slow client before the daemon gives up
/// on it. A client that falls this far behind is disconnected; when it
/// reconnects it reads the history and picks up from there.
const OUTBOX_CAPACITY: usize = 4096;

/// How many requests one client may have waiting for an answer. Past it,
/// the daemon reads nothing more from it until one is answered.
const MAX_IN_FLIGHT: usize = 256;

/// The rest of a request, after whatever had to happen in arrival order.
type Answer = Pin<Box<dyn Future<Output = Result<Response, Failure>> + Send>>;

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

    /// The connection it goes to.
    pub(crate) const fn connection(&self) -> ConnectionId {
        self.outbox.connection
    }

    /// Whether this is `subscription` on `connection`.
    pub(crate) fn is(&self, connection: ConnectionId, subscription: RequestId) -> bool {
        self.outbox.connection == connection && self.subscription == subscription
    }
}

/// Serves one client until it hangs up, falls too far behind, or the
/// daemon stops.
///
/// The read loop never waits on a Task, on the client or on a copy: each
/// request is queued with its Task in the order it arrived, and its answer
/// is waited for and sent from a task of its own. A message's Attachments
/// are copied from that task too, and the requests after it for the same
/// Task wait for it there.
pub(crate) async fn serve(
    stream: UnixStream,
    registry: Arc<Registry>,
    connection: ConnectionId,
    mut shutdown: watch::Receiver<bool>,
) {
    // Who is on the other end, for the requests only a UI may make.
    let peer = stream
        .peer_cred()
        .ok()
        .and_then(|credentials| credentials.pid());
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
        subscriptions: Arc::default(),
        requests: JoinSet::new(),
        line: Line::default(),
        peer,
    };
    // Kept across turns of the loop: a frame half read stays half read.
    let mut read = pin!(read_frame(reader));
    loop {
        tokio::select! {
            (reader, frame) = &mut read, if client.requests.len() < MAX_IN_FLIGHT => {
                match frame {
                    Ok(Some(frame)) => client.handle(frame).await,
                    Ok(None) => break,
                    Err(error) => {
                        tracing::info!(%connection, %error, "closing a connection that sent something unreadable");
                        break;
                    }
                }
                read.set(read_frame(reader));
            }
            Some(finished) = client.requests.join_next(), if !client.requests.is_empty() => {
                if let Err(error) = finished
                    && error.is_panic()
                {
                    tracing::error!(%connection, %error, "a request failed");
                }
            }
            () = overflow.notified() => {
                tracing::warn!(%connection, "a client fell too far behind; closing its connection");
                break;
            }
            _ = shutdown.changed() => break,
        }
    }
    client.close();
    // Subscriptions still hold the outbox, so the sender won't see it close
    // by itself.
    sender.abort();
    tracing::debug!(%connection, "client disconnected");
}

/// Reads the next frame, handing the reader back with it.
async fn read_frame(
    mut reader: OwnedReadHalf,
) -> (OwnedReadHalf, Result<Option<ClientFrame>, FrameError>) {
    let frame = read_message(&mut reader).await;
    (reader, frame)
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
            tracing::error!(%error, "couldn't write to a client; closing its connection");
            break;
        }
    }
}

/// What a subscription watches.
#[derive(Debug)]
enum Watched {
    Task(TaskHandle),
    List,
    /// The client hosts Computer use's consent prompt and overlay.
    ComputerUse,
}

/// A connected client, the subscriptions it holds and the requests it
/// waits on.
struct Client {
    registry: Arc<Registry>,
    outbox: Outbox,
    /// Shared with the requests that wait, so a subscription that fails
    /// can take itself out.
    subscriptions: Arc<Mutex<HashMap<RequestId, Watched>>>,
    requests: JoinSet<()>,
    /// The requests for each Task still on their way to it off the read
    /// loop.
    line: Line,
    /// The client's process id, when the kernel says it.
    peer: Option<i32>,
}

impl Client {
    /// Starts `frame`'s request and answers it from a task of its own.
    async fn handle(&mut self, frame: ClientFrame) {
        let ClientFrame { id, request } = frame;
        let answer = match self.start(id, request).await {
            Ok(answer) => answer,
            Err(failure) => Box::pin(ready(Err(failure))),
        };
        let outbox = self.outbox.clone();
        self.requests.spawn(async move {
            let outcome = match answer.await {
                Ok(response) => Outcome::Ok(response),
                Err(failure) => Outcome::Err(failure),
            };
            outbox.respond(id, outcome).await;
        });
    }

    /// Does what has to happen in arrival order: queues the request with
    /// its Task, or registers the subscription. Returns the rest.
    async fn start(&mut self, id: RequestId, request: Request) -> Result<Answer, Failure> {
        // While Computer use runs, Claude's pointer could make the request
        // in the Concierge app itself (ADR 0022).
        self.registry
            .shared
            .computer_use
            .refuse_during_session(&request)?;
        match request {
            Request::SubscribeTask { task } => self.subscribe_task(id, task).await,
            Request::SubscribeTaskList => self.subscribe_list(id),
            Request::SubscribeComputerUse => {
                peer::may_host(self.peer)?;
                self.subscribe_computer_use(id)
            }
            // Answered in arrival order, so an overlay acknowledged before a
            // later request counts before it.
            computer_use @ (Request::AnswerComputerUseConsent { .. }
            | Request::OverlayShown { .. }
            | Request::StopComputerUse { .. }) => Ok(Box::pin(ready(answer_computer_use(
                &self.registry,
                self.outbox.connection,
                self.peer,
                computer_use,
            )))),
            Request::Unsubscribe { subscription } => {
                self.unsubscribe(subscription)?;
                Ok(Box::pin(ready(Ok(Response::Done))))
            }
            command @ (Request::SendMessage { .. }
            | Request::SetModel { .. }
            | Request::SetThinkingLevel { .. }
            | Request::Interrupt { .. }
            | Request::AnswerPermission { .. }
            | Request::AnswerQuestion { .. }
            | Request::SetApprovalMode { .. }
            | Request::SetAccessLevel { .. }
            | Request::SetGrant { .. }
            | Request::RenameTask { .. }
            | Request::MoveTask { .. }
            | Request::Archive { .. }
            | Request::Unarchive { .. }
            | Request::DeleteTask { .. }
            | Request::AttachFolder { .. }
            | Request::DetachFolder { .. }) => self.act_in_order(command).await,
            // A Project's Tasks hear that its Folders changed before any later
            // request on this connection reaches them.
            change
            @ (Request::AttachProjectFolder { .. } | Request::DetachProjectFolder { .. }) => {
                let answered = answer_project(&self.registry, change).await;
                Ok(Box::pin(ready(answered)))
            }
            query => Ok(Box::pin(answer(Arc::clone(&self.registry), query))),
        }
    }

    /// Queues a request for one Task, after the ones that came before it
    /// for that Task. Copying a message's Attachments happens off the read
    /// loop: until that message is queued, later requests for the same Task
    /// wait their turn with it, and other Tasks' requests don't wait.
    /// Stopping, archiving or deleting the Task waits for no copy: it
    /// stops the messages still on their way, whose copies are removed.
    async fn act_in_order(&mut self, request: Request) -> Result<Answer, Failure> {
        let task = task_of(&request)?;
        if let Request::DeleteTask { trash, .. } = request {
            self.line.stop(task);
            let registry = Arc::clone(&self.registry);
            return Ok(Box::pin(async move {
                registry.delete_task(task, trash).await?;
                Ok(Response::Done)
            }));
        }
        if matches!(request, Request::Interrupt { .. } | Request::Archive { .. }) {
            self.line.stop(task);
            return act(&self.registry, task, request).await;
        }
        let message = matches!(request, Request::SendMessage { .. });
        let copies =
            matches!(&request, Request::SendMessage { attachments, .. } if !attachments.is_empty());
        let Some(place) = self.line.join(task, message, copies) else {
            return act(&self.registry, task, request).await;
        };
        let registry = Arc::clone(&self.registry);
        Ok(Box::pin(async move {
            place.run(act(&registry, task, request)).await?.await
        }))
    }

    async fn subscribe_task(&self, id: RequestId, task: TaskId) -> Result<Answer, Failure> {
        let handle = self.registry.task(task).await?;
        let pending = {
            let mut subscriptions = lock(&self.subscriptions);
            check_new(&subscriptions, id)?;
            let pending = handle.subscribe(Subscriber::new(id, self.outbox.clone()));
            subscriptions.insert(id, Watched::Task(handle));
            pending
        };
        let subscriptions = Arc::clone(&self.subscriptions);
        Ok(Box::pin(async move {
            match pending.reply().await {
                Ok(state) => Ok(Response::TaskSubscribed {
                    state: Box::new(state),
                }),
                Err(failure) => {
                    lock(&subscriptions).remove(&id);
                    Err(failure)
                }
            }
        }))
    }

    fn subscribe_list(&self, id: RequestId) -> Result<Answer, Failure> {
        {
            let mut subscriptions = lock(&self.subscriptions);
            check_new(&subscriptions, id)?;
            self.registry
                .subscribe_list(Subscriber::new(id, self.outbox.clone()));
            subscriptions.insert(id, Watched::List);
        }
        let registry = Arc::clone(&self.registry);
        let subscriptions = Arc::clone(&self.subscriptions);
        let connection = self.outbox.connection;
        Ok(Box::pin(async move {
            match registry.list(true).await {
                Ok(tasks) => Ok(Response::TaskListSubscribed { tasks }),
                Err(failure) => {
                    lock(&subscriptions).remove(&id);
                    registry.unsubscribe_list(connection, id);
                    Err(failure)
                }
            }
        }))
    }

    fn subscribe_computer_use(&self, id: RequestId) -> Result<Answer, Failure> {
        let state = {
            let mut subscriptions = lock(&self.subscriptions);
            check_new(&subscriptions, id)?;
            subscriptions.insert(id, Watched::ComputerUse);
            self.registry
                .shared
                .computer_use
                .subscribe_host(Subscriber::new(id, self.outbox.clone()))
        };
        Ok(Box::pin(ready(Ok(Response::ComputerUseSubscribed {
            state,
        }))))
    }

    fn unsubscribe(&self, subscription: RequestId) -> Result<(), Failure> {
        let watched = lock(&self.subscriptions)
            .remove(&subscription)
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::UnknownSubscription,
                    format!("This connection has no subscription {subscription}."),
                )
            })?;
        self.end(subscription, watched);
        Ok(())
    }

    fn end(&self, subscription: RequestId, watched: Watched) {
        let connection = self.outbox.connection;
        match watched {
            Watched::Task(handle) => handle.unsubscribe(connection, subscription),
            Watched::List => self.registry.unsubscribe_list(connection, subscription),
            Watched::ComputerUse => self
                .registry
                .shared
                .computer_use
                .unsubscribe_host(connection, subscription),
        }
    }

    /// Drops the requests still waiting and every subscription.
    fn close(&mut self) {
        self.requests.abort_all();
        let subscriptions = mem::take(&mut *lock(&self.subscriptions));
        for (subscription, watched) in subscriptions {
            self.end(subscription, watched);
        }
    }
}

fn check_new(subscriptions: &HashMap<RequestId, Watched>, id: RequestId) -> Result<(), Failure> {
    if subscriptions.contains_key(&id) {
        return Err(Failure::new(
            FailureKind::InvalidRequest,
            format!("Request id {id} is already in use on this connection."),
        ));
    }
    Ok(())
}

/// Answers a request the registry handles by itself, in no particular
/// order with the requests around it.
async fn answer(registry: Arc<Registry>, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::ListTasks { archived } => Response::Tasks {
            tasks: registry.list(archived).await?,
        },
        Request::CreateTask {
            access,
            approval_mode,
            project,
            folders,
            grants,
        } => Response::Task {
            task: registry
                .create(access, approval_mode, project, folders, grants)
                .await?,
        },
        contents @ (Request::History { .. }
        | Request::Outputs { .. }
        | Request::TaskDirectories { .. }
        | Request::FindFiles { .. }
        | Request::Search { .. }) => return answer_contents(&registry, contents).await,
        claude @ (Request::CheckClaude | Request::SignInClaude { .. } | Request::CancelSignIn) => {
            return answer_claude(&registry, claude).await;
        }
        Request::CheckGrants => Response::Grants {
            statuses: registry.check_grants().await,
        },
        settings @ (Request::NewTaskDefaults
        | Request::SetNewTaskDefaults { .. }
        | Request::Diagnostics
        | Request::NetworkSettings
        | Request::SetNetworkSettings { .. }) => return answer_settings(&registry, settings).await,
        storage @ (Request::Storage | Request::TaskStorage { .. } | Request::TrashFiles { .. }) => {
            return answer_storage(&registry, storage).await;
        }
        connectors @ (Request::Connectors { .. } | Request::SetConnectors { .. }) => {
            return answer_connectors(&registry, connectors).await;
        }
        request if account::is_account(&request) => {
            return account::answer(&registry.shared.account, request).await;
        }
        restart @ (Request::RestartWhenIdle { .. }
        | Request::CancelRestart
        | Request::RestartStatus) => answer_restart(&registry, &restart),
        automation => return answer_automation(&registry, automation).await,
    })
}

/// Answers a request for what Tasks hold: a Task's history, its outputs,
/// its directories, the files it could attach, and a search of every Task.
async fn answer_contents(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::History {
            task,
            before,
            limit,
        } => Response::History {
            page: registry.history(task, before, limit).await?,
        },
        Request::Outputs { task } => Response::Outputs {
            outputs: registry.outputs(task).await?,
        },
        Request::TaskDirectories { task } => Response::TaskDirectories {
            directories: registry.task_directories(task).await?,
        },
        Request::FindFiles { task, query, limit } => Response::Files {
            files: files::find(registry, task, &query, limit).await?,
        },
        Request::Search { query, limit } => Response::SearchResults {
            hits: registry.search(query, limit).await?,
        },
        // `answer` sends only these requests here.
        other => return answer_automation(registry, other).await,
    })
}

/// Answers a request about Connectors: what each scope gets, and changing
/// it (ADR 0056).
async fn answer_connectors(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::SetConnectors {
            scope,
            replace,
            changes,
        } => {
            connectors::set(registry, scope, replace, changes).await?;
            Response::Done
        }
        Request::Connectors { scope } => Response::Connectors {
            report: Box::new(connectors::report(&registry.shared, scope).await?),
        },
        // `answer` sends only Connectors' requests here.
        other => return answer_automation(registry, other).await,
    })
}

/// Answers a request about the user's `claude`: checking it, and signing
/// in to it (ADR 0050).
async fn answer_claude(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::SignInClaude { method } => {
            registry.sign_in_claude(method).await?;
            Response::Done
        }
        Request::CancelSignIn => {
            registry.cancel_sign_in().await;
            Response::Done
        }
        // `CheckClaude`, the one request about `claude` left.
        _ => Response::Claude {
            check: Box::new(registry.check_claude().await),
        },
    })
}

/// Answers a request from Settings: the defaults new Tasks start with, the
/// daemon's diagnostics (ADR 0040), and the hosts sandboxes reach
/// (ADR 0048).
async fn answer_settings(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::NetworkSettings => Response::NetworkSettings {
            settings: Box::new(network::read(&registry.shared).await),
        },
        Request::SetNetworkSettings { allow, servers } => Response::NetworkSettings {
            settings: Box::new(network::set(&registry.shared, allow, servers).await?),
        },
        Request::SetNewTaskDefaults { defaults } => Response::NewTaskDefaults {
            defaults: remembered::set(&registry.shared, defaults).await?,
            models: registry.shared.offered.models(),
        },
        Request::Diagnostics => Response::Diagnostics {
            diagnostics: Box::new(diagnostics::gather(registry).await),
        },
        // `NewTaskDefaults`, the one request from Settings left.
        _ => Response::NewTaskDefaults {
            defaults: remembered::read(&registry.shared.store).await?,
            models: registry.shared.offered.models(),
        },
    })
}

/// Answers a request about what Concierge keeps on disk (ADR 0051).
async fn answer_storage(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::TaskStorage { task } => Response::TaskStorage {
            task: Box::new(storage::task_storage(registry, task).await?),
        },
        Request::TrashFiles { paths } => Response::Trashed {
            outcome: Box::new(storage::trash(registry, paths).await?),
        },
        // `Storage`, the one request about storage left.
        _ => Response::Storage {
            report: Box::new(storage::report(registry).await?),
        },
    })
}

/// Answers a request about restarting the daemon (ADR 0025).
fn answer_restart(registry: &Registry, request: &Request) -> Response {
    let shared = &registry.shared;
    let busy = || u32::try_from(shared.busy_tasks()).unwrap_or(u32::MAX);
    match request {
        &Request::RestartWhenIdle { now } => {
            let waiting = if now { 0 } else { busy() };
            tracing::info!(now, waiting, "a client asked the daemon to restart");
            shared.restart.request(now);
            Response::Restarting { waiting }
        }
        Request::CancelRestart => {
            shared.restart.cancel();
            Response::Done
        }
        // `RestartStatus`, the one request about restarting left.
        _ => match shared.restart.pending() {
            PendingRestart::None => Response::Done,
            PendingRestart::Now => Response::Restarting { waiting: 0 },
            PendingRestart::WhenIdle => Response::Restarting { waiting: busy() },
        },
    }
}

/// Answers an overlay host about Computer use.
///
/// Consent and the overlay's acknowledgement count only from a host on a
/// process outside every Task (ADR 0022); stopping counts from anyone.
fn answer_computer_use(
    registry: &Registry,
    from: ConnectionId,
    peer: Option<i32>,
    request: Request,
) -> Result<Response, Failure> {
    let broker = &registry.shared.computer_use;
    match request {
        Request::AnswerComputerUseConsent {
            task,
            request,
            allow,
        } => {
            peer::may_host(peer)?;
            broker.answer(from, task, &request, allow)?;
        }
        Request::OverlayShown { task } => {
            peer::may_host(peer)?;
            broker.overlay_shown(from, task)?;
        }
        Request::StopComputerUse { task } => broker.stop(task),
        other => return Err(misrouted(&other)),
    }
    Ok(Response::Done)
}

/// Answers a request about Automations and their Runs.
async fn answer_automation(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::ListAutomations => Response::Automations {
            automations: registry.automations().await?,
        },
        Request::CreateAutomation { spec, connectors } => Response::Automation {
            automation: Box::new(registry.create_automation(spec, connectors).await?),
        },
        Request::UpdateAutomation {
            automation,
            spec,
            connectors,
        } => Response::Automation {
            automation: Box::new(
                registry
                    .update_automation(automation, spec, connectors)
                    .await?,
            ),
        },
        Request::SetAutomationEnabled {
            automation,
            enabled,
        } => Response::Automation {
            automation: Box::new(registry.set_automation_enabled(automation, enabled).await?),
        },
        Request::PlaceAutomation { automation, before } => {
            registry.place_automation(automation, before).await?;
            Response::Done
        }
        Request::DeleteAutomation { automation } => {
            registry.delete_automation(automation).await?;
            Response::Done
        }
        Request::RotateWebhookSecret { automation } => Response::Automation {
            automation: Box::new(registry.rotate_webhook_secret(automation).await?),
        },
        run => return answer_run(registry, run).await,
    })
}

/// Answers a request about an Automation's Runs.
async fn answer_run(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::AutomationRuns { automation, limit } => Response::Runs {
            runs: registry.automation_runs(automation, limit).await?,
        },
        Request::RunOfTask { task } => Response::RunOfTask {
            run: registry.run_of_task(task).await?,
        },
        Request::RunAutomationNow { automation } => Response::Run {
            run: registry.run_automation_now(automation).await?,
        },
        Request::TriggerAutomation { automation } => Response::Run {
            run: registry.trigger_automation(automation).await?,
        },
        project => return answer_project(registry, project).await,
    })
}

/// Answers a request about Projects.
async fn answer_project(registry: &Registry, request: Request) -> Result<Response, Failure> {
    let project = match request {
        Request::ListProjects => {
            return Ok(Response::Projects {
                projects: registry.projects().await?,
            });
        }
        Request::OpenInstructions { project } => {
            return Ok(Response::Instructions {
                path: registry.open_instructions(project).await?,
            });
        }
        Request::PreviewInstructions { project } => {
            return Ok(Response::InstructionsPreview {
                preview: registry.preview_instructions(project).await?,
            });
        }
        Request::ProjectMemory { project } => {
            return Ok(Response::Memory {
                memory: registry.project_memory(project).await?,
            });
        }
        Request::ProjectOutputs { project } => {
            return Ok(Response::ProjectOutputs {
                outputs: registry.project_outputs(project).await?,
            });
        }
        Request::DeleteProject { project } => {
            registry.delete_project(project).await?;
            return Ok(Response::Done);
        }
        Request::CreateProject { name, folders } => registry.create_project(name, folders).await?,
        Request::RenameProject { project, name } => registry.rename_project(project, name).await?,
        Request::AttachProjectFolder { project, path } => {
            registry.attach_project_folder(project, &path).await?
        }
        Request::DetachProjectFolder { project, path } => {
            registry.detach_project_folder(project, &path).await?
        }
        order => return answer_order(registry, order).await,
    };
    Ok(Response::Project { project })
}

/// Answers a request that pins or unpins a Task, or places a Task or a
/// Project in its list (ADR 0028, 0030). These take their turn with each
/// other, not with the Task's other requests: placing one reads where the
/// others sit.
async fn answer_order(registry: &Registry, request: Request) -> Result<Response, Failure> {
    match request {
        Request::PinTask { task, before } => registry.pin(task, before).await?,
        Request::UnpinTask { task } => registry.unpin(task).await?,
        Request::PlaceTask {
            task,
            next_to,
            below,
        } => registry.place_task(task, next_to, below).await?,
        Request::PlaceProject { project, before } => {
            registry.place_project(project, before).await?;
        }
        other => return Err(misrouted(&other)),
    }
    Ok(Response::Done)
}

/// The Task a request that tells one Task to do something is for.
fn task_of(request: &Request) -> Result<TaskId, Failure> {
    match request {
        Request::SendMessage { task, .. }
        | Request::SetModel { task, .. }
        | Request::SetThinkingLevel { task, .. }
        | Request::Interrupt { task }
        | Request::AnswerPermission { task, .. }
        | Request::AnswerQuestion { task, .. }
        | Request::SetApprovalMode { task, .. }
        | Request::SetAccessLevel { task, .. }
        | Request::SetGrant { task, .. }
        | Request::RenameTask { task, .. }
        | Request::MoveTask { task, .. }
        | Request::Archive { task }
        | Request::Unarchive { task }
        | Request::DeleteTask { task, .. }
        | Request::AttachFolder { task, .. }
        | Request::DetachFolder { task, .. } => Ok(*task),
        other => Err(misrouted(other)),
    }
}

/// Queues a request that tells `task` to do something, a message once its
/// Attachments are copied. Returns the wait for the Task's answer.
async fn act(registry: &Registry, task: TaskId, request: Request) -> Result<Answer, Failure> {
    let handle = registry.task(task).await?;
    let pending = match request {
        Request::SendMessage {
            text, attachments, ..
        } => {
            let copies = attachments::copy_in(registry, task, &attachments).await?;
            return Ok(sent(handle.send(text, copies.clone()), copies));
        }
        Request::SetApprovalMode { approval_mode, .. } => {
            let pending = handle.set_approval_mode(approval_mode);
            return Ok(remembering(
                registry,
                pending,
                Choice::ApprovalMode(approval_mode),
            ));
        }
        Request::SetAccessLevel { access, .. } => {
            let pending = handle.set_access_level(access);
            return Ok(remembering(registry, pending, Choice::Access(access)));
        }
        Request::AttachFolder { path, .. } => handle.attach_folder(folder::resolve(&path).await?),
        Request::DetachFolder { path, .. } => handle.detach_folder(folder::candidates(&path).await),
        other => direct(registry, &handle, other).await?,
    };
    Ok(Box::pin(async move {
        pending.reply().await?;
        Ok(Response::Done)
    }))
}

/// Queues a request the Task takes as it comes: a model or thinking level,
/// an interrupt, an answer, a Grant or the archive, or else filing it.
async fn direct(
    registry: &Registry,
    handle: &TaskHandle,
    request: Request,
) -> Result<Pending<()>, Failure> {
    Ok(match request {
        Request::SetModel { model, .. } => handle.set_model(options::chosen_model(model)?),
        Request::SetThinkingLevel { level, .. } => handle.set_thinking_level(level),
        Request::Interrupt { .. } => handle.interrupt(),
        Request::AnswerPermission {
            request, answer, ..
        } => handle.answer(request, answer),
        Request::AnswerQuestion {
            request, answer, ..
        } => handle.answer_question(request, answer),
        Request::SetGrant { grant, enabled, .. } => handle.set_grant(grant, enabled),
        Request::Archive { .. } => handle.archive(),
        Request::Unarchive { .. } => handle.unarchive(),
        filing => file(registry, handle, filing).await?,
    })
}

/// The answer to a change of a Task's Access level or Approval mode. Once
/// the Task has made it, the next new Task starts with `choice` too
/// (ADR 0032); a change the Task refused isn't remembered.
fn remembering(registry: &Registry, pending: Pending<()>, choice: Choice) -> Answer {
    let shared = Arc::clone(&registry.shared);
    Box::pin(async move {
        pending.reply().await?;
        remembered::remember(&shared, choice).await;
        Ok(Response::Done)
    })
}

/// Queues a request that renames a Task or moves it between Projects
/// (ADR 0028).
async fn file(
    registry: &Registry,
    handle: &TaskHandle,
    request: Request,
) -> Result<Pending<()>, Failure> {
    match request {
        Request::RenameTask { title, .. } => Ok(handle.rename(record::chosen_title(&title)?)),
        Request::MoveTask { project, .. } => {
            if let Some(project) = project {
                // Fails for a Project the store doesn't know.
                registry.project(project).await?;
            }
            Ok(handle.move_to(project))
        }
        other => Err(misrouted(&other)),
    }
}

/// The answer to a message. A Task whose actor ended before it took the
/// message never will, so the copies of its Attachments are removed here;
/// the actor removes them itself when it refuses the message.
fn sent(pending: Pending<()>, copies: Vec<PathBuf>) -> Answer {
    Box::pin(async move {
        let ended = pending.ended();
        let Some(answer) = pending.answer().await else {
            attachments::remove(&copies).await;
            return Err(ended);
        };
        answer.map(|()| Response::Done)
    })
}

fn misrouted(request: &Request) -> Failure {
    Failure::new(
        FailureKind::Internal,
        format!("The daemon routed {request:?} to the wrong place."),
    )
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Pending, sent};

    #[tokio::test]
    async fn a_message_the_task_never_took_leaves_no_copies() {
        let directory = tempfile::tempdir().unwrap();
        let copy = directory.path().join("receipt.pdf");
        fs::write(&copy, "pdf").unwrap();

        let answer = sent(Pending::never_taken(), vec![copy.clone()]).await;

        assert!(answer.unwrap_err().message.contains("stopped"));
        assert!(!copy.exists());
    }
}
