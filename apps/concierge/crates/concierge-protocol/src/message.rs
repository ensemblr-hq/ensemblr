//! What goes over a connection once the handshake is done: the frames, the
//! updates a subscription pushes, and (in `request` and `response`) what a
//! client asks and the daemon answers.

use std::fmt;

use concierge_core::TaskId;
use serde::{Deserialize, Serialize};

use crate::composer::ClaudeOptions;
pub use crate::failure::{Failure, FailureKind};
use crate::question::{QuestionPrompt, QuestionResolution};
use crate::request::Request;
use crate::response::Response;
use crate::task::{
    AnswerId, ContextWindowUsage, Entry, HeldMessage, PermissionPrompt, Resolution,
    RunningSubagent, Sharing, TaskInfo, TaskStatus, TurnOutcome, WaitingChange,
};
use crate::wire;

/// Identifies a request on its connection. The client picks it, and must
/// not reuse one on the same connection. A subscription is identified by
/// the id of the request that opened it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub u64);

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A request from a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientFrame {
    /// The id its response comes back under.
    pub id: RequestId,
    /// What the client asks for.
    pub request: Request,
}

/// What the daemon sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum ServerFrame {
    /// The answer to a request.
    Response {
        /// The request's id.
        id: RequestId,
        /// The answer.
        outcome: Outcome,
    },
    /// Something changed that a subscription covers.
    Update {
        /// The id of the request that opened the subscription.
        subscription: RequestId,
        /// What changed.
        update: Update,
    },
    /// This subscription ended because its view could not fit one frame.
    SubscriptionEnded {
        /// The request that opened the subscription.
        subscription: RequestId,
    },
}

/// Whether a request succeeded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// It did.
    Ok(Response),
    /// It didn't.
    Err(Failure),
}

/// A change a subscription covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Update {
    /// A new entry in the Task's history.
    Entry {
        /// The entry.
        entry: Entry,
    },
    /// Claude started another answer, which the
    /// [`Update::Text`] updates after it are part of. Whatever streamed before
    /// it is complete or was cut off.
    AnswerStarted {
        /// Which answer it is.
        #[serde(with = "wire::id")]
        answer: AnswerId,
    },
    /// More of the answer Claude is writing.
    Text {
        /// The text it adds.
        delta: String,
    },
    /// The Task's status changed.
    Status {
        /// The new status.
        status: TaskStatus,
    },
    /// Claude asks before using a tool. Sent again with a waiting request's
    /// id when what approval says about the call changed, to replace it.
    PermissionRequested {
        /// The request.
        prompt: PermissionPrompt,
    },
    /// A permission request no longer waits.
    PermissionResolved {
        /// The request, from [`PermissionPrompt::request`].
        request: String,
        /// How it ended.
        resolution: Resolution,
    },
    /// Claude asks the user Questions and waits for the answers.
    QuestionAsked {
        /// The Questions.
        prompt: QuestionPrompt,
    },
    /// Questions no longer wait.
    QuestionResolved {
        /// The request, from [`QuestionPrompt::request`].
        request: String,
        /// How it ended.
        resolution: QuestionResolution,
    },
    /// Claude finished a turn.
    TurnFinished {
        /// How it ended.
        outcome: TurnOutcome,
    },
    /// A Task's title, Folders, Approval mode, archive state or status
    /// changed. A Task list subscription gets this for every Task, a Task
    /// subscription for its own.
    TaskChanged {
        /// The Task as it is now.
        task: TaskInfo,
    },
    /// A Task was deleted. A Task list subscription gets this for every
    /// Task, a Task subscription for its own, after which nothing more
    /// comes for it.
    TaskDeleted {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// The models or slash commands the Task's `claude` offers changed.
    OptionsChanged {
        /// What it offers now.
        options: ClaudeOptions,
    },
    /// A Subagent started or ended. The Task stays at work while any runs,
    /// even after Claude's turn ended.
    SubagentsChanged {
        /// The Subagents running now, in the order they started.
        running: Vec<RunningSubagent>,
    },
    /// How full the Task's context window is changed: Claude answered, or
    /// Claude Code compacted the conversation.
    ContextWindowChanged {
        /// How full it is now, or `None` when that isn't known until
        /// Claude's next answer.
        context_window: Option<ContextWindowUsage>,
    },
    /// The Connectors changed: a `claude` reported them, or the defaults,
    /// a Project, an Automation or a Task now say something else about
    /// them. A Task list subscription gets this; a client showing
    /// Connectors asks for them again.
    ConnectorsChanged,
    /// The messages written here that wait for another Machine's turn
    /// changed.
    HeldChanged {
        /// All of them now, oldest first. A message that leaves the list
        /// without an entry for it in the history was dropped, and the
        /// daemon records a notice saying so.
        held: Vec<HeldMessage>,
    },
    /// The changes that wait for the turn at work to end changed: one came,
    /// or the turn ended and they all took effect.
    WaitingChanged {
        /// All of them now, oldest first.
        changes: Vec<WaitingChange>,
    },
    /// Who shares the Task changed: a Collaborator was invited or removed,
    /// or this Machine's Account was removed from it (ADR 0086).
    SharingChanged {
        /// Who shares it now.
        sharing: Sharing,
    },
    /// Who in the other Accounts that share the Task is typing in it
    /// changed.
    TypingChanged {
        /// Their email addresses now, in the order they started typing.
        typing: Vec<String>,
    },
    /// The Projects changed, here or on another Machine: a client showing
    /// them asks for them again. A Task list subscription gets this.
    ProjectsChanged,
    /// The Automations changed, here or on another Machine: a client showing
    /// them asks for them again. A Task list subscription gets this.
    AutomationsChanged,
    /// The models a Harness offers changed: a client showing them, as a new
    /// Task's composer does, asks for the new Task defaults again. A Task
    /// list subscription gets this.
    ModelsChanged,
    /// A Task asks to use Computer use this turn.
    ComputerUseConsent {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The question.
        request: String,
    },
    /// A consent question closed: answered, timed out or withdrawn.
    ComputerUseConsentResolved {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The question.
        request: String,
    },
    /// A Task's Computer use overlay should appear or go.
    ComputerUseOverlay {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Whether it shows from now on.
        visible: bool,
        /// The keys that stop the session, as the desktop describes the
        /// shortcut it bound, for the overlay to show. `None` when the
        /// overlay goes, or from a daemon that doesn't say.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kill_switch: Option<String>,
    },
}

#[cfg(test)]
pub(crate) mod tests;
