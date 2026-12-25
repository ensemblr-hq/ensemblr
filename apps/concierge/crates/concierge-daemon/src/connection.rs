//! One client's connection: the handshake, its requests and the updates
//! its subscriptions push.

use std::collections::HashMap;
use std::fmt;
use std::future::{Future, ready};
use std::mem;
use std::path::PathBuf;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use concierge_core::{FolderMode, TaskId};
use concierge_protocol::frame::{FrameError, read_message, write_message};
use concierge_protocol::handshake::{HANDSHAKE_TIMEOUT, Hello, HelloReply};
use concierge_protocol::{
    ClientFrame, Failure, FailureKind, Outcome, PROTOCOL_VERSION, Request, RequestId, Response,
    ServerFrame, Update,
};
use ensemblr_update::{
    App,
    daemon::{DesktopConnection, DesktopProcess, Updates},
};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{Notify, mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::folder;
use crate::options;
use crate::peer;
use crate::registry::Registry;
use crate::remembered::{self, Choice};
use crate::task::{Pending, Sent, TaskHandle, attachments, record};
use order::Line;
use projects::answer_project;

mod answer;
mod order;
mod projects;
mod skills;

use answer::{answer, answer_computer_use};

/// How many frames may wait for a slow client before the daemon gives up
/// on it. A client that falls this far behind is disconnected; when it
/// reconnects it reads the history and picks up from there.
const OUTBOX_CAPACITY: usize = 4096;

/// How long an updating daemon gives replies in flight to reach the app.
const SHUTDOWN_DRAIN: Duration = Duration::from_secs(1);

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
/// Task wait for it there. For `connection` from `stream`, socket credentials
/// gate UI-only requests and identify the desktop for an update restart.
/// Partial frames survive requests in `registry` until the client hangs up
/// or `shutdown` is set.
pub(crate) async fn serve(
    stream: UnixStream,
    registry: Arc<Registry>,
    connection: ConnectionId,
    mut shutdown: watch::Receiver<bool>,
) {
    let peer = stream
        .peer_cred()
        .ok()
        .and_then(|credentials| credentials.pid());
    let (mut reader, mut writer) = stream.into_split();
    let (client_name, desktop) = match timeout(
        HANDSHAKE_TIMEOUT,
        handshake(&mut reader, &mut writer, &registry.shared.updates.worker),
    )
    .await
    {
        Ok(Ok(client)) => client,
        Ok(Err(reason)) => {
            tracing::info!(%connection, %reason, "turned a client away");
            return;
        }
        Err(_) => {
            tracing::info!(%connection, "a client didn't finish the handshake in time");
            return;
        }
    };
    let requester = desktop.as_ref().and(peer).and_then(DesktopProcess::capture);
    tracing::debug!(%connection, client = %client_name, "client connected");

    let (frames, outgoing) = mpsc::channel(OUTBOX_CAPACITY);
    let overflow = Arc::new(Notify::new());
    let outbox = Outbox {
        connection,
        frames,
        overflow: Arc::clone(&overflow),
    };
    let mut sender = tokio::spawn(send_frames(writer, outgoing));
    let mut client = Client {
        registry,
        outbox,
        subscriptions: Arc::default(),
        requests: JoinSet::new(),
        line: Line::default(),
        peer,
        desktop: requester,
    };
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
    if *shutdown.borrow() {
        let finish = async { while client.requests.join_next().await.is_some() {} };
        let _elapsed = timeout(SHUTDOWN_DRAIN, finish).await;
    }
    client.close();
    drop(client);
    if !*shutdown.borrow() || timeout(SHUTDOWN_DRAIN, &mut sender).await.is_err() {
        sender.abort();
    }
    tracing::debug!(%connection, "client disconnected");
}

/// Reads the next frame, handing the reader back with it.
async fn read_frame(
    mut reader: OwnedReadHalf,
) -> (OwnedReadHalf, Result<Option<ClientFrame>, FrameError>) {
    let frame = read_message(&mut reader).await;
    (reader, frame)
}

/// Answers `reader`'s hello on `writer`. Returns the client name and its desktop
/// guard registered with `updates`, or the reason it was turned away.
async fn handshake(
    reader: &mut OwnedReadHalf,
    writer: &mut OwnedWriteHalf,
    updates: &Arc<Updates>,
) -> Result<(String, Option<DesktopConnection>), String> {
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
            "Update Concierge, then restart it. These versions don't match: \
             {PROTOCOL_VERSION} here, and {} speaks version {}.",
            hello.client, hello.protocol
        );
        reject(writer, reason.clone()).await;
        return Err(reason);
    }
    let welcome = HelloReply::Welcome {
        protocol: PROTOCOL_VERSION,
        daemon: env!("CARGO_PKG_VERSION").to_owned(),
    };
    let desktop = updates.register_client(App::Concierge, &hello.client, true);
    write_message(writer, &welcome)
        .await
        .map_err(|error| error.to_string())?;
    Ok((hello.client, desktop))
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

/// Writes `outgoing` to `writer`, dropping oversized updates and failing only
/// the affected oversized response. Returns when the outbox or connection closes.
async fn send_frames(mut writer: OwnedWriteHalf, mut outgoing: mpsc::Receiver<ServerFrame>) {
    while let Some(frame) = outgoing.recv().await {
        match write_message(&mut writer, &frame).await {
            Ok(()) => {}
            Err(FrameError::BadLength { length }) => {
                tracing::warn!(bytes = length, "a frame is too big to send; dropping it");
                if let ServerFrame::Response { id, .. } = frame {
                    let failed = ServerFrame::Response {
                        id,
                        outcome: Outcome::Err(Failure::new(
                            FailureKind::Internal,
                            "Something went wrong. Try again.",
                        )),
                    };
                    if let Err(error) = write_message(&mut writer, &failed).await {
                        tracing::error!(%error, "couldn't write to a client; closing its connection");
                        break;
                    }
                }
            }
            Err(error) => {
                tracing::error!(%error, "couldn't write to a client; closing its connection");
                break;
            }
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
    /// The desktop that opened this connection, when its start time was readable.
    desktop: Option<DesktopProcess>,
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

    /// Handles `request` for `id` in arrival order and returns the remaining work.
    /// Computer use gates requests an automated pointer could make (ADR 0022).
    /// Overlay acknowledgments and changes to Project Folders take effect
    /// before later requests. Update installs, automation changes and Project
    /// deletion run independently so a disconnect cannot leave them half done.
    async fn start(&mut self, id: RequestId, request: Request) -> Result<Answer, Failure> {
        self.registry
            .shared
            .computer_use
            .refuse_during_session(&request)?;
        match request {
            update @ Request::Updates(concierge_protocol::UpdateRequest::Watch { .. }) => {
                peer::may_host(self.peer)?;
                Ok(Box::pin(answer(Arc::clone(&self.registry), update)))
            }
            Request::Updates(update) => {
                peer::may_host(self.peer)?;
                let registry = Arc::clone(&self.registry);
                let desktop = self.desktop;
                let running = tokio::spawn(async move {
                    crate::updates::answer(&registry, update, desktop).await
                });
                Ok(Box::pin(async move {
                    running.await.map_err(|error| {
                        tracing::error!(%error, "the application update request failed");
                        Failure::new(FailureKind::Internal, "The update request couldn't finish.")
                    })?
                }))
            }
            Request::SubscribeTask { task } => self.subscribe_task(id, task).await,
            Request::SubscribeTaskList => self.subscribe_list(id),
            Request::SubscribeComputerUse => {
                peer::may_host(self.peer)?;
                self.subscribe_computer_use(id)
            }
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
            | Request::SetHarness { .. }
            | Request::SetAccount { .. }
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
            | Request::DetachFolder { .. }
            | Request::InviteCollaborator { .. }
            | Request::RemoveCollaborator { .. }
            | Request::SetTyping { .. }) => self.act_in_order(command).await,
            change @ (Request::AttachProjectFolder { .. }
            | Request::DetachProjectFolder { .. }
            | Request::SetFolderMode { .. }) => {
                let answered = answer_project(&self.registry, change).await;
                Ok(Box::pin(ready(answered)))
            }
            whole @ (Request::RunAutomationNow { .. }
            | Request::TriggerAutomation { .. }
            | Request::CreateAutomation { .. }
            | Request::UpdateAutomation { .. }
            | Request::SetAutomationEnabled { .. }
            | Request::DeleteAutomation { .. }
            | Request::RotateWebhookSecret { .. }
            | Request::DeleteProject { .. }) => {
                let running = tokio::spawn(answer(Arc::clone(&self.registry), whole));
                Ok(Box::pin(async move {
                    running.await.unwrap_or_else(|error| {
                        tracing::error!(%error, "a request the daemon finishes alone failed");
                        Err(Failure::new(
                            FailureKind::Internal,
                            "The daemon couldn't finish this request.",
                        ))
                    })
                }))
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
        // Filing waits for the Project lock and the actor off the read
        // loop, so an Interrupt can still reach the Task meanwhile.
        let prepares = copies || matches!(request, Request::MoveTask { .. });
        let Some(place) = self.line.join(task, message, prepares) else {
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

/// The Task a request that tells one Task to do something is for.
fn task_of(request: &Request) -> Result<TaskId, Failure> {
    match request {
        Request::SendMessage { task, .. }
        | Request::SetModel { task, .. }
        | Request::SetThinkingLevel { task, .. }
        | Request::SetHarness { task, .. }
        | Request::SetAccount { task, .. }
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
        | Request::DetachFolder { task, .. }
        | Request::InviteCollaborator { task, .. }
        | Request::RemoveCollaborator { task, .. }
        | Request::SetTyping { task, .. } => Ok(*task),
        other => Err(misrouted(other)),
    }
}

/// Queues a request that tells `task` to do something, a message once its
/// Attachments are copied. Returns the wait for the Task's answer.
async fn act(registry: &Registry, task: TaskId, request: Request) -> Result<Answer, Failure> {
    let handle = registry.task(task).await?;
    let pending = match request {
        Request::SendMessage {
            text,
            attachments,
            without_unmapped,
            ..
        } => {
            let copies = attachments::copy_in(registry, task, &attachments).await?;
            return Ok(sent(
                handle.send(text, copies.clone(), without_unmapped),
                copies,
            ));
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
        Request::AttachFolder {
            path, read_only, ..
        } => handle.attach_folder(
            folder::resolve(&path).await?,
            FolderMode::read_only_if(read_only),
        ),
        Request::DetachFolder { path, .. } => handle.detach_folder(folder::candidates(&path).await),
        Request::MoveTask { project, .. } => {
            registry.move_task(task, project).await?;
            return Ok(Box::pin(ready(Ok(Response::Done))));
        }
        other => direct(&handle, other)?,
    };
    Ok(Box::pin(async move {
        pending.reply().await?;
        Ok(Response::Done)
    }))
}

/// Queues a request the Task takes as it comes: a model or thinking level,
/// an interrupt, an answer, a Grant or the archive, or else filing it.
fn direct(handle: &TaskHandle, request: Request) -> Result<Pending<()>, Failure> {
    Ok(match request {
        Request::SetModel { model, .. } => handle.set_model(options::chosen_model(model)?),
        Request::SetThinkingLevel { level, .. } => handle.set_thinking_level(level),
        Request::SetHarness { harness, .. } => handle.set_harness(harness),
        Request::SetAccount { account, .. } => handle.set_account(account),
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
        Request::InviteCollaborator { email, .. } => handle.invite_collaborator(email),
        Request::RemoveCollaborator { account, .. } => handle.remove_collaborator(account),
        Request::SetTyping { typing, .. } => handle.set_typing(typing),
        Request::RenameTask { title, .. } => handle.rename(record::chosen_title(&title)?),
        other => return Err(misrouted(&other)),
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

/// The answer to a message. A Task whose actor ended before it took the
/// message never will, so the copies of its Attachments are removed here;
/// the actor removes them itself when it refuses the message, and keeps
/// them while it holds one for another Machine's turn.
fn sent(pending: Pending<Sent>, copies: Vec<PathBuf>) -> Answer {
    Box::pin(async move {
        let ended = pending.ended();
        let Some(answer) = pending.answer().await else {
            attachments::remove(&copies).await;
            return Err(ended);
        };
        answer.map(|sent| match sent {
            Sent::Done => Response::Done,
            Sent::Held => Response::Held,
        })
    })
}

fn misrouted(request: &Request) -> Failure {
    Failure::new(
        FailureKind::Internal,
        format!("Something went wrong. Try again. (misrouted {request:?})"),
    )
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use concierge_protocol::Response;

    use super::{Pending, Sent, sent};

    #[tokio::test]
    async fn a_message_the_task_never_took_leaves_no_copies() {
        let directory = tempfile::tempdir().unwrap();
        let copy = directory.path().join("receipt.pdf");
        fs::write(&copy, "pdf").unwrap();

        let answer = sent(Pending::never_taken(), vec![copy.clone()]).await;

        assert!(answer.unwrap_err().message.contains("stopped"));
        assert!(!copy.exists());
    }

    #[tokio::test]
    async fn a_message_that_waits_for_another_machines_turn_answers_held_and_keeps_its_copies() {
        let directory = tempfile::tempdir().unwrap();
        let copy = directory.path().join("receipt.pdf");
        fs::write(&copy, "pdf").unwrap();

        let answer = sent(Pending::answered(Ok(Sent::Held)), vec![copy.clone()]).await;

        assert!(matches!(answer, Ok(Response::Held)), "{answer:?}");
        assert!(copy.exists());
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[tokio::test]
    async fn oversized_frames_leave_the_connection_usable() {
        let (server, mut client) = UnixStream::pair().unwrap();
        let (_, writer) = server.into_split();
        let (outgoing, receiver) = mpsc::channel(4);
        let sending = tokio::spawn(send_frames(writer, receiver));
        outgoing
            .send(ServerFrame::Update {
                subscription: RequestId(1),
                update: Update::Text {
                    delta: "x".repeat(17 * 1024 * 1024),
                },
            })
            .await
            .unwrap();
        outgoing
            .send(ServerFrame::Response {
                id: RequestId(2),
                outcome: Outcome::Ok(Response::SkillText {
                    text: "x".repeat(17 * 1024 * 1024),
                }),
            })
            .await
            .unwrap();
        outgoing
            .send(ServerFrame::Response {
                id: RequestId(3),
                outcome: Outcome::Ok(Response::SkillText {
                    text: "small".into(),
                }),
            })
            .await
            .unwrap();
        drop(outgoing);
        let failed: ServerFrame = read_message(&mut client).await.unwrap().unwrap();
        assert!(matches!(
            failed,
            ServerFrame::Response {
                id: RequestId(2),
                outcome: Outcome::Err(Failure {
                    kind: FailureKind::Internal,
                    ..
                })
            }
        ));
        let next: ServerFrame = read_message(&mut client).await.unwrap().unwrap();
        assert!(matches!(
            next,
            ServerFrame::Response {
                id: RequestId(3),
                outcome: Outcome::Ok(_)
            }
        ));
        sending.await.unwrap();
    }
}
