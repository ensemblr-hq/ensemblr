//! One client's connection: the handshake, its requests and the updates
//! its subscriptions push.

use std::collections::HashMap;
use std::future::{Future, ready};
use std::mem;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use concierge_core::{FolderMode, TaskId};
use concierge_protocol::handshake::{HANDSHAKE_TIMEOUT, Hello, HelloReply};
use concierge_protocol::{
    AnswerId, ClientFrame, Failure, FailureKind, Outcome, PROTOCOL_VERSION, Request, RequestId,
    Response, ServerFrame, Update,
};
use ensemblr_socket::tasks::Tasks;
use ensemblr_update::{
    App,
    daemon::{DesktopConnection, DesktopProcess, Updates},
};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::folder;
use crate::options;
use crate::peer;
use crate::registry::Registry;
use crate::registry::lock;
use crate::remembered::{self, Choice};
use crate::task::{Pending, Sent, TaskHandle, attachments, record};
use order::Line;

mod answer;
mod order;
mod projects;
mod skills;

use answer::{answer, answer_computer_use};

/// How long an updating daemon gives replies in flight to reach the app.
const SHUTDOWN_DRAIN: Duration = Duration::from_secs(1);

/// The rest of a request, after whatever had to happen in arrival order.
type Answer = Pin<Box<dyn Future<Output = Result<Response, Failure>> + Send>>;

pub(crate) use ensemblr_socket::server::ConnectionId;
use ensemblr_socket::server::{Kind, Overflow, ServerWire};
pub(crate) type Outbox = ensemblr_socket::server::Outbox<Wire>;
pub(crate) type Subscriber = ensemblr_socket::server::Subscriber<Wire>;
/// The daemon's protocol adapter for the shared connection pump.
#[derive(Debug)]
pub(crate) struct Wire;
impl ServerWire for Wire {
    type Id = RequestId;
    type Frame = ServerFrame;
    type Outcome = Outcome;
    type Update = Update;
    const OVERFLOW: Overflow = Overflow::Disconnect;
    /// Frames `outcome` as the response to `id`.
    fn answer(id: RequestId, outcome: Outcome) -> ServerFrame {
        ServerFrame::Response { id, outcome }
    }
    /// Frames `value` for subscription `id`.
    fn update(id: RequestId, value: Update) -> ServerFrame {
        ServerFrame::Update {
            subscription: id,
            update: value,
        }
    }
    /// Classifies `frame` for accounting and fallback.
    fn kind(frame: &ServerFrame) -> Kind<RequestId> {
        match frame {
            ServerFrame::Response { id, .. } => Kind::Answer(*id),
            ServerFrame::Update { subscription, .. } => Kind::Update(*subscription),
            ServerFrame::SubscriptionEnded { subscription } => Kind::Answer(*subscription),
        }
    }
    /// Returns a small failure for response `id`.
    fn failed(id: RequestId) -> ServerFrame {
        Self::answer(
            id,
            Outcome::Err(Failure::new(
                FailureKind::Internal,
                "This view is too large to display. Queued messages may still run.",
            )),
        )
    }
    /// Returns the terminal frame for subscription `id`.
    fn ended(id: RequestId) -> ServerFrame {
        ServerFrame::SubscriptionEnded { subscription: id }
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
    shutdown: watch::Receiver<bool>,
    peer: Option<i32>,
) {
    let (mut reader, mut writer) = stream.into_split();
    let (client_name, desktop) =
        match handshake(&mut reader, &mut writer, &registry.shared.updates.worker).await {
            Ok(client) => client,
            Err(reason) => {
                tracing::info!(%connection, %reason, "turned a client away");
                return;
            }
        };
    let requester = desktop.as_ref().and(peer).and_then(DesktopProcess::capture);
    tracing::debug!(%connection, client = %client_name, "client connected");

    let subscriptions = Arc::default();
    let watched = Arc::clone(&subscriptions);
    let registry_writer = Arc::clone(&registry);
    ensemblr_socket::server::serve::<Wire, _>(
        reader,
        writer,
        connection,
        shutdown,
        |outbox| Client {
            registry,
            outbox,
            subscriptions,
            line: Line::default(),
            peer,
            desktop: requester,
        },
        move |event| {
            if let ensemblr_socket::server::Written::TooLarge(id) = event {
                let removed = lock(&watched).remove(&id);
                if let Some(watched) = removed {
                    end(&registry_writer, connection, id, watched);
                }
            }
        },
    )
    .await;
}

/// Registers a valid hello from `reader` before replying on `writer`, using `updates`.
/// Returns the client's name and desktop guard, or a hello error.
async fn handshake(
    reader: &mut OwnedReadHalf,
    writer: &mut OwnedWriteHalf,
    updates: &Arc<Updates>,
) -> Result<(String, Option<DesktopConnection>), ensemblr_socket::server::GreetError> {
    use ensemblr_socket::server::{Refused, greet};
    greet(
        reader,
        writer,
        HANDSHAKE_TIMEOUT,
        PROTOCOL_VERSION,
        |hello: &Hello| hello.protocol,
        |hello| {
            let desktop = updates.register_client(App::Concierge, &hello.client, true);
            let welcome = HelloReply::Welcome {
                protocol: PROTOCOL_VERSION,
                daemon: env!("CARGO_PKG_VERSION").to_owned(),
            };
            (welcome, (hello.client, desktop))
        },
        |refused| {
            let reason = match refused {
                Refused::Malformed => "That isn't a Concierge client's hello.".to_owned(),
                Refused::Version(hello) => format!(
                    "Update Concierge, then restart it. These versions don't match: \
                     {PROTOCOL_VERSION} here, and {} speaks version {}.",
                    hello.client, hello.protocol
                ),
            };
            HelloReply::Rejected {
                protocol: PROTOCOL_VERSION,
                reason,
            }
        },
    )
    .await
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
    /// The requests for each Task still on their way to it off the read
    /// loop.
    line: Line,
    /// The client's process id, when the kernel says it.
    peer: Option<i32>,
    /// The desktop that opened this connection, when its start time was readable.
    desktop: Option<DesktopProcess>,
}

impl Client {
    /// Handles `request` for `id` in arrival order and returns the remaining work.
    /// Computer use gates requests an automated pointer could make (ADR 0022).
    /// Overlay acknowledgments and changes to Project Folders take effect
    /// before later requests. Update installs, automation changes, Project
    /// deletion and changes to Project Folders run on a task of the daemon's, so
    /// a disconnect cannot leave them half done.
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
                let tasks = registry.shared.tasks.clone();
                Ok(finished_alone(&tasks, async move {
                    crate::updates::answer(&registry, update, desktop).await
                }))
            }
            Request::SubscribeTask { task, showing } => {
                self.subscribe_task(id, task, showing).await
            }
            Request::SubscribeTaskList => self.subscribe_list(id),
            Request::SubscribeComputerUse => {
                peer::may_host(self.peer)?;
                self.subscribe_computer_use(id)
            }
            computer_use @ (Request::AnswerComputerUseConsent { .. }
            | Request::OverlayShown { .. }
            | Request::StopComputerUse { .. }) => Ok(Box::pin(ready(answer_computer_use(
                &self.registry,
                self.outbox.connection(),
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
            | Request::StopSubagent { .. }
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
                let request = answer(Arc::clone(&self.registry), change);
                let answered = finished_alone(&self.registry.shared.tasks, request).await;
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
                let request = answer(Arc::clone(&self.registry), whole);
                Ok(finished_alone(&self.registry.shared.tasks, request))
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

    /// Registers `task` under `id` for a client that was `showing` that answer
    /// when it was cut off, if any. Returns its opening answer, or a lookup or
    /// duplicate-id failure.
    async fn subscribe_task(
        &self,
        id: RequestId,
        task: TaskId,
        showing: Option<AnswerId>,
    ) -> Result<Answer, Failure> {
        let handle = self.registry.task(task).await?;
        let pending = {
            let mut subscriptions = lock(&self.subscriptions);
            check_new(&subscriptions, id)?;
            let pending = handle.subscribe(Subscriber::new(id, self.outbox.clone()), showing);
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

    /// Registers list subscription `id` and returns its opening answer or a duplicate-id failure.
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
        let connection = self.outbox.connection();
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

    /// Registers the Computer use host under `id`, returning its state or a duplicate-id failure.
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

    /// Withdraws `subscription`, returning an unknown-subscription failure when it is absent.
    fn unsubscribe(&self, subscription: RequestId) -> Result<(), Failure> {
        let watched = lock(&self.subscriptions)
            .remove(&subscription)
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::UnknownSubscription,
                    format!("This connection has no subscription {subscription}."),
                )
            })?;
        end(
            &self.registry,
            self.outbox.connection(),
            subscription,
            watched,
        );
        Ok(())
    }

    /// Withdraws every subscription, leaving independent jobs to the pump.
    fn close(&mut self) {
        let subscriptions = mem::take(&mut *lock(&self.subscriptions));
        for (subscription, watched) in subscriptions {
            end(
                &self.registry,
                self.outbox.connection(),
                subscription,
                watched,
            );
        }
    }
}

/// Runs `request` at once as one of the daemon's `tasks`, which dropping the
/// returned answer leaves running. The answer is the request's own, or an
/// internal failure when its task panics or the stopping daemon drops it.
fn finished_alone(
    tasks: &Tasks,
    request: impl Future<Output = Result<Response, Failure>> + Send + 'static,
) -> Answer {
    let running = tasks.spawn(request);
    Box::pin(async move {
        match running.await {
            Ok(Some(answered)) => answered,
            ended => {
                let error = ended.err();
                tracing::error!(?error, "a request the daemon finishes alone failed");
                Err(Failure::new(
                    FailureKind::Internal,
                    "The daemon couldn't finish this request.",
                ))
            }
        }
    })
}

impl ensemblr_socket::server::Requests for Client {
    type Frame = ClientFrame;
    /// Starts `frame` in wire order, puts its reply in `jobs` and continues reading.
    async fn start(&mut self, frame: ClientFrame, jobs: &mut JoinSet<()>) -> bool {
        let ClientFrame { id, request } = frame;
        let answer = match self.start(id, request).await {
            Ok(answer) => answer,
            Err(failure) => Box::pin(ready(Err(failure))),
        };
        let outbox = self.outbox.clone();
        jobs.spawn(async move {
            let outcome = match answer.await {
                Ok(response) => Outcome::Ok(response),
                Err(failure) => Outcome::Err(failure),
            };
            outbox.respond(id, outcome).await;
        });
        true
    }
    /// Gives `jobs` a shutdown grace for `reason`, then withdraws all watches.
    async fn finish(mut self, mut jobs: JoinSet<()>, reason: ensemblr_socket::server::End) -> bool {
        let stopping = reason == ensemblr_socket::server::End::Stopping;
        if stopping {
            let _elapsed = timeout(SHUTDOWN_DRAIN, async {
                while jobs.join_next().await.is_some() {}
            })
            .await;
        }
        jobs.abort_all();
        self.close();
        stopping
    }
}
impl Drop for Client {
    /// Withdraws watches if this connection is cancelled during dispatch.
    fn drop(&mut self) {
        self.close();
    }
}
/// Ends `watched` in `registry` for `subscription` on `connection` outside the registry mutex.
fn end(registry: &Registry, connection: ConnectionId, subscription: RequestId, watched: Watched) {
    match watched {
        Watched::Task(handle) => handle.unsubscribe(connection, subscription),
        Watched::List => registry.unsubscribe_list(connection, subscription),
        Watched::ComputerUse => registry
            .shared
            .computer_use
            .unsubscribe_host(connection, subscription),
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
        | Request::StopSubagent { task, .. }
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
        Request::StopSubagent { call, .. } => handle.stop_subagent(call),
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
