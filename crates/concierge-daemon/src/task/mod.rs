//! Tasks while the daemon runs: one actor each, reached through a
//! [`TaskHandle`].
//!
//! The actor owns the Task's `claude` session and everything live about it:
//! its status, the answer being streamed, the permission requests waiting
//! and the clients subscribed to it. Every change goes through it in order,
//! so a client that subscribes sees a consistent snapshot and then every
//! change after it, nothing twice and nothing missed.

mod actor;
mod approval;
pub(crate) mod record;

use concierge_core::ApprovalMode;
use concierge_protocol::{Failure, FailureKind, PermissionAnswer, RequestId, TaskState};
use tokio::sync::{mpsc, oneshot};

use crate::connection::{ConnectionId, Subscriber};

pub(crate) use actor::{Initial, spawn};

/// Where a command's answer goes.
type Reply<T> = oneshot::Sender<Result<T, Failure>>;

/// What a Task's actor can be asked to do.
#[derive(Debug)]
enum Command {
    Send {
        text: String,
        reply: Reply<()>,
    },
    Interrupt {
        reply: Reply<()>,
    },
    Answer {
        request: String,
        answer: PermissionAnswer,
        reply: Reply<()>,
    },
    SetApprovalMode {
        mode: ApprovalMode,
        reply: Reply<()>,
    },
    Archive {
        reply: Reply<()>,
    },
    Unarchive {
        reply: Reply<()>,
    },
    Subscribe {
        subscriber: Subscriber,
        reply: Reply<TaskState>,
    },
    Unsubscribe {
        connection: ConnectionId,
        subscription: RequestId,
    },
    /// Stops the Task's `claude`, if it runs, and ends the actor.
    Stop {
        reply: oneshot::Sender<()>,
    },
}

/// Talks to one Task's actor. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct TaskHandle {
    commands: mpsc::UnboundedSender<Command>,
}

impl TaskHandle {
    /// Sends the user's next message.
    pub(crate) async fn send(&self, text: String) -> Result<(), Failure> {
        self.call(|reply| Command::Send { text, reply }).await
    }

    /// Stops the turn in progress.
    pub(crate) async fn interrupt(&self) -> Result<(), Failure> {
        self.call(|reply| Command::Interrupt { reply }).await
    }

    /// Answers a permission request.
    pub(crate) async fn answer(
        &self,
        request: String,
        answer: PermissionAnswer,
    ) -> Result<(), Failure> {
        self.call(|reply| Command::Answer {
            request,
            answer,
            reply,
        })
        .await
    }

    /// Changes the Approval mode.
    pub(crate) async fn set_approval_mode(&self, mode: ApprovalMode) -> Result<(), Failure> {
        self.call(|reply| Command::SetApprovalMode { mode, reply })
            .await
    }

    /// Archives the Task.
    pub(crate) async fn archive(&self) -> Result<(), Failure> {
        self.call(|reply| Command::Archive { reply }).await
    }

    /// Brings the Task back from the archive.
    pub(crate) async fn unarchive(&self) -> Result<(), Failure> {
        self.call(|reply| Command::Unarchive { reply }).await
    }

    /// Adds a subscriber and returns the state it starts from.
    pub(crate) async fn subscribe(&self, subscriber: Subscriber) -> Result<TaskState, Failure> {
        self.call(|reply| Command::Subscribe { subscriber, reply })
            .await
    }

    /// Removes a subscriber. Removing one that isn't there does nothing.
    pub(crate) fn unsubscribe(&self, connection: ConnectionId, subscription: RequestId) {
        // An actor that has ended has no subscribers left to remove.
        let _ended = self.commands.send(Command::Unsubscribe {
            connection,
            subscription,
        });
    }

    /// Stops the Task's `claude` and ends the actor. Returns once both are
    /// done.
    pub(crate) async fn stop(&self) {
        let (reply, stopped) = oneshot::channel();
        if self.commands.send(Command::Stop { reply }).is_ok() {
            // An error means the actor ended by itself, which is as good.
            let _ended = stopped.await;
        }
    }

    async fn call<T>(&self, command: impl FnOnce(Reply<T>) -> Command) -> Result<T, Failure> {
        let (reply, answer) = oneshot::channel();
        self.commands.send(command(reply)).map_err(|_| stopped())?;
        answer.await.map_err(|_| stopped())?
    }
}

fn stopped() -> Failure {
    Failure::new(
        FailureKind::Internal,
        "The Task has stopped because the daemon is shutting down.",
    )
}
