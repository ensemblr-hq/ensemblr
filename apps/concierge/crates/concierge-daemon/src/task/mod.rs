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
pub(crate) mod attachments;
pub(crate) mod cut_off;
pub(crate) mod failed;
pub(crate) mod launch;
pub(crate) mod outputs;
mod prompt;
pub(crate) mod record;
mod sandbox;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use concierge_core::{
    AccessLevel, AccountChoice, AccountId, ApprovalMode, ConnectorChange, EnsemblrProject, Folder,
    FolderMode, Grant, Harness, MachineId, Model, Name, ProjectId, TaskId, ThinkingLevel,
};
use concierge_event::Recorded;
use concierge_protocol::{
    AnswerId, Failure, FailureKind, PermissionAnswer, QuestionAnswer, RequestId, TaskState,
};
use ensemblr_sync::wire::AccountInfo;
use tokio::sync::{mpsc, oneshot};

use crate::agents;
use crate::connection::{ConnectionId, Subscriber};
use crate::registry::unknown_task;
use crate::sync::turns::{Claim, Holder};

pub(crate) use actor::{archived, bridge_admission};

pub(crate) use actor::{Conversation, Initial, Warm, spawn};
pub(crate) use sandbox::{Sandboxed, Sandboxing};

/// Where a command's answer goes.
type Reply<T> = oneshot::Sender<Result<T, Failure>>;

/// What became of a message the user sent a Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    /// It is in the Task's history and on its way to Claude.
    Done,
    /// Another Machine runs a turn in the Task, or, for a message from
    /// Ensemblr, the Task is busy, so it waits here, unrecorded, until that
    /// turn ends (ADR 0077, ADR 0124).
    Held,
}

/// How the tools that start agents reach a Task's actor, for the Harness of
/// one launch. It doesn't keep the actor running.
#[derive(Debug, Clone)]
pub(crate) struct AgentLine {
    actor: mpsc::WeakUnboundedSender<Command>,
    /// The launch's number. A call can outlive its Harness by a moment, and
    /// must not be taken for one of the Harness that follows.
    launch: u64,
}

impl AgentLine {
    /// A line to `actor` for the launch numbered `launch`. Returns it.
    fn new(actor: mpsc::WeakUnboundedSender<Command>, launch: u64) -> Self {
        Self { actor, launch }
    }

    /// Passes `call` to the actor. Returns where its answer arrives, or
    /// `None` once the actor is gone. An actor whose Harness isn't this
    /// launch's any more drops it unanswered.
    pub(crate) fn ask(&self, call: agents::Call) -> Option<oneshot::Receiver<agents::Answer>> {
        let (answer, answered) = oneshot::channel();
        let launch = self.launch;
        self.actor
            .upgrade()?
            .send(Command::Agents {
                launch,
                call,
                answer,
            })
            .is_ok()
            .then_some(answered)
    }
}

/// What a Task's actor can be asked to do.
#[derive(Debug)]
enum Command {
    Send {
        text: String,
        /// The Attachments, already copied into the Task's Scratch.
        attachments: Vec<PathBuf>,
        /// Sends it although the Task has Folders this Machine hasn't
        /// mapped (ADR 0076).
        without_unmapped: bool,
        reply: Reply<Sent>,
    },
    Interrupt {
        reply: Reply<()>,
    },
    /// Stops the running Subagent the call `call` started, and no other.
    StopSubagent {
        call: String,
        reply: Reply<()>,
    },
    /// The agent called one of the tools it starts agents with (ADR 0326).
    Agents {
        /// The launch of the Harness that made the call.
        launch: u64,
        call: agents::Call,
        answer: oneshot::Sender<agents::Answer>,
    },
    /// The Task is free: the oldest message from Ensemblr it holds goes.
    ReleaseBridge,
    Answer {
        request: String,
        answer: PermissionAnswer,
        reply: Reply<()>,
    },
    AnswerQuestion {
        request: String,
        answer: QuestionAnswer,
        reply: Reply<()>,
    },
    SetApprovalMode {
        mode: ApprovalMode,
        reply: Reply<()>,
    },
    SetModel {
        model: Option<Model>,
        reply: Reply<()>,
    },
    SetThinkingLevel {
        level: Option<ThinkingLevel>,
        reply: Reply<()>,
    },
    SetHarness {
        harness: Harness,
        reply: Reply<()>,
    },
    SetAccessLevel {
        level: AccessLevel,
        reply: Reply<()>,
    },
    SetGrant {
        grant: Grant,
        enabled: bool,
        reply: Reply<()>,
    },
    /// Changes what the Task says about Connectors, after forgetting
    /// what it said with `replace`.
    SetConnectors {
        replace: bool,
        changes: Vec<ConnectorChange>,
        reply: Reply<()>,
    },
    /// Links the Task itself to these Ensemblr Projects, instead of what
    /// it linked before.
    SetEnsemblrProjects {
        projects: Vec<EnsemblrProject>,
        reply: Reply<()>,
    },
    /// Titles, pins, places or moves the Task.
    File {
        change: Filing,
        reply: Reply<()>,
    },
    Archive {
        reply: Reply<()>,
    },
    Unarchive {
        reply: Reply<()>,
    },
    /// Stops the Task's `claude`, if it runs, records that the Task is
    /// deleted and ends the actor.
    Delete {
        reply: Reply<()>,
    },
    AttachFolder {
        folder: Folder,
        mode: FolderMode,
        reply: Reply<()>,
    },
    /// Makes the Folder attached under one of `candidates`, the Task's own
    /// or its Project's, `mode` for the Task (ADR 0093).
    SetFolderMode {
        candidates: Vec<PathBuf>,
        mode: FolderMode,
        reply: Reply<()>,
    },
    DetachFolder {
        /// The paths the Folder may be attached under.
        candidates: Vec<PathBuf>,
        reply: Reply<()>,
    },
    /// The kill switch stopped the Task's Computer use: record `notice`
    /// and interrupt the turn.
    ComputerUseStopped {
        notice: String,
        reply: Reply<()>,
    },
    /// The Folders or the name of `project` changed.
    ProjectChanged {
        project: ProjectId,
    },
    /// `project`'s linked Ensemblr Projects went from `before` to `after`.
    ProjectEnsemblrProjectsChanged {
        project: ProjectId,
        before: Vec<EnsemblrProject>,
        after: Vec<EnsemblrProject>,
    },
    /// `project`'s `folder` went from `before` to `after` (ADR 0093), or was
    /// detached with no `after`.
    ProjectFolderModeChanged {
        project: ProjectId,
        folder: Folder,
        before: FolderMode,
        after: Option<FolderMode>,
    },
    /// Other Machines wrote `recorded` in this Task (ADR 0073). With
    /// `rebuilt`, the store folded the Task's rows again, so clients read
    /// its history again.
    Remote {
        recorded: Vec<Recorded>,
        rebuilt: bool,
    },
    /// Which Machine runs a turn in this Task, if any, changed (ADR 0077).
    TurnsChanged,
    /// A renewal of the lease numbered `epoch` found the turn taken by the
    /// Machine `holder`.
    LeaseLost {
        holder: Holder,
        epoch: u64,
    },
    /// A claim for a turn that runs without a lease, started in the
    /// background as the lease numbered `epoch`, ended.
    Leased {
        epoch: u64,
        claim: Claim,
    },
    /// Invites the Account with the address `email` into the Task
    /// (ADR 0066).
    InviteCollaborator {
        email: String,
        reply: Reply<()>,
    },
    /// What the Sync server said of the address an invitation names.
    Found {
        found: Result<AccountInfo, Failure>,
        reply: Reply<()>,
    },
    /// Removes the Collaborator `account` from the Task.
    RemoveCollaborator {
        account: AccountId,
        reply: Reply<()>,
    },
    /// The user types in the Task, or stopped.
    SetTyping {
        typing: bool,
        reply: Reply<()>,
    },
    /// Someone in another Account, at `email` on `machine`, types in the
    /// Task, or stopped.
    Typing {
        email: String,
        machine: MachineId,
        typing: bool,
    },
    Subscribe {
        subscriber: Subscriber,
        /// The answer the client was showing when it was cut off.
        showing: Option<AnswerId>,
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
    /// Says where this Machine has the Task's own Folder attached under one
    /// of `candidates`, or with `None` that it has it nowhere (ADR 0076).
    MapFolder {
        candidates: Vec<PathBuf>,
        path: Option<Folder>,
        reply: Reply<()>,
    },
}

/// How the user files a Task (ADR 0028).
#[derive(Debug)]
enum Filing {
    /// Gives it the title the user chose.
    Rename(Name),
    /// Pins it at a rank among the pinned Tasks, or unpins it with `None`.
    Pin(Option<i64>),
    /// Puts it at a place among the unpinned Tasks of its list (ADR 0030).
    Place(i64),
    /// Moves it into a Project, or out of its Project with `None`.
    Move(Option<ProjectId>),
    /// Picks the Account its first message takes it to (ADR 0097).
    Account(AccountChoice),
}

/// Talks to one Task's actor. Cheap to clone.
///
/// Each command is queued for the actor the moment it's called, so
/// commands reach it in the order they were made; the [`Pending`] it
/// returns waits for the answer.
#[derive(Debug, Clone)]
pub(crate) struct TaskHandle {
    commands: mpsc::UnboundedSender<Command>,
    gone: Gone,
}

/// What a command fails with when the actor ended without answering it:
/// the Task was deleted, or the daemon is stopping.
#[derive(Debug, Clone)]
struct Gone {
    task: TaskId,
    /// Set by the actor once the deletion is recorded, before it answers.
    deleted: Arc<AtomicBool>,
}

impl Gone {
    fn failure(&self) -> Failure {
        if self.deleted.load(Ordering::Acquire) {
            unknown_task(self.task)
        } else {
            stopped()
        }
    }
}

impl TaskHandle {
    /// Sends the user's next message, with `attachments` already copied
    /// into the Task's Scratch. With `without_unmapped`, it goes although
    /// the Task has Folders this Machine hasn't mapped.
    pub(crate) fn send(
        &self,
        text: String,
        attachments: Vec<PathBuf>,
        without_unmapped: bool,
    ) -> Pending<Sent> {
        self.enqueue(|reply| Command::Send {
            text,
            attachments,
            without_unmapped,
            reply,
        })
    }

    /// Nudges delivery of this Task's durable Ensemblr queue without waiting for the actor.
    pub(crate) fn release_bridge(&self) -> Result<(), Failure> {
        self.commands
            .send(Command::ReleaseBridge)
            .map_err(|_| self.gone.failure())
    }

    /// Stops the turn in progress.
    pub(crate) fn interrupt(&self) -> Pending<()> {
        self.enqueue(|reply| Command::Interrupt { reply })
    }

    /// Stops the running Subagent the call `call` started, and no other.
    pub(crate) fn stop_subagent(&self, call: String) -> Pending<()> {
        self.enqueue(|reply| Command::StopSubagent { call, reply })
    }

    /// Answers a permission request.
    pub(crate) fn answer(&self, request: String, answer: PermissionAnswer) -> Pending<()> {
        self.enqueue(|reply| Command::Answer {
            request,
            answer,
            reply,
        })
    }

    /// Answers, or declines, Claude's Questions.
    pub(crate) fn answer_question(&self, request: String, answer: QuestionAnswer) -> Pending<()> {
        self.enqueue(|reply| Command::AnswerQuestion {
            request,
            answer,
            reply,
        })
    }

    /// Changes the Approval mode.
    pub(crate) fn set_approval_mode(&self, mode: ApprovalMode) -> Pending<()> {
        self.enqueue(|reply| Command::SetApprovalMode { mode, reply })
    }

    /// Picks the model the Task runs on from its next turn, or Claude
    /// Code's default with `None`.
    pub(crate) fn set_model(&self, model: Option<Model>) -> Pending<()> {
        self.enqueue(|reply| Command::SetModel { model, reply })
    }

    /// Picks the Task's thinking level from its next turn, or Claude
    /// Code's default with `None`.
    pub(crate) fn set_thinking_level(&self, level: Option<ThinkingLevel>) -> Pending<()> {
        self.enqueue(|reply| Command::SetThinkingLevel { level, reply })
    }

    /// Moves the Task to `harness` before its first message (ADR 0088).
    pub(crate) fn set_harness(&self, harness: Harness) -> Pending<()> {
        self.enqueue(|reply| Command::SetHarness { harness, reply })
    }

    /// Changes the Access level. The Task's `claude` stops and starts again
    /// at the new level with the next message.
    pub(crate) fn set_access_level(&self, level: AccessLevel) -> Pending<()> {
        self.enqueue(|reply| Command::SetAccessLevel { level, reply })
    }

    /// Switches `grant` on or off. The Task's `claude` stops and starts
    /// again with the new Grants with the next message.
    pub(crate) fn set_grant(&self, grant: Grant, enabled: bool) -> Pending<()> {
        self.enqueue(|reply| Command::SetGrant {
            grant,
            enabled,
            reply,
        })
    }

    /// Changes what the Task says about Connectors (ADR 0056). Like a Grant
    /// change, the Task's `claude` stops and starts again with them with
    /// the next message.
    pub(crate) fn set_connectors(
        &self,
        replace: bool,
        changes: Vec<ConnectorChange>,
    ) -> Pending<()> {
        self.enqueue(|reply| Command::SetConnectors {
            replace,
            changes,
            reply,
        })
    }

    /// Links the Task itself to `projects`, its Project's links aside.
    pub(crate) fn set_ensemblr_projects(&self, projects: Vec<EnsemblrProject>) -> Pending<()> {
        self.enqueue(|reply| Command::SetEnsemblrProjects { projects, reply })
    }

    /// Picks the Account the Task's first message takes it to (ADR 0097).
    pub(crate) fn set_account(&self, account: AccountChoice) -> Pending<()> {
        self.enqueue(|reply| Command::File {
            change: Filing::Account(account),
            reply,
        })
    }

    /// Gives the Task the title the user chose.
    pub(crate) fn rename(&self, title: Name) -> Pending<()> {
        self.enqueue(|reply| Command::File {
            change: Filing::Rename(title),
            reply,
        })
    }

    /// Pins the Task at `rank` among the pinned Tasks, or unpins it with
    /// `None`.
    pub(crate) fn set_pinned(&self, rank: Option<i64>) -> Pending<()> {
        self.enqueue(|reply| Command::File {
            change: Filing::Pin(rank),
            reply,
        })
    }

    /// Puts the Task at `place` among the unpinned Tasks of its list.
    pub(crate) fn set_place(&self, place: i64) -> Pending<()> {
        self.enqueue(|reply| Command::File {
            change: Filing::Place(place),
            reply,
        })
    }

    /// Moves the Task into `project`, or out of its Project with `None`.
    /// The Task's `claude` stops and starts again in its new place with the
    /// next message.
    pub(crate) fn move_to(&self, project: Option<ProjectId>) -> Pending<()> {
        self.enqueue(|reply| Command::File {
            change: Filing::Move(project),
            reply,
        })
    }

    /// Archives the Task.
    pub(crate) fn archive(&self) -> Pending<()> {
        self.enqueue(|reply| Command::Archive { reply })
    }

    /// Brings the Task back from the archive.
    pub(crate) fn unarchive(&self) -> Pending<()> {
        self.enqueue(|reply| Command::Unarchive { reply })
    }

    /// Deletes the Task, stopping its `claude`. The actor ends once the
    /// deletion is recorded.
    pub(crate) fn delete(&self) -> Pending<()> {
        self.enqueue(|reply| Command::Delete { reply })
    }

    /// Whether the actor has ended, or is about to: its Task was deleted,
    /// or the daemon is stopping.
    pub(crate) fn has_ended(&self) -> bool {
        self.commands.is_closed() || self.gone.deleted.load(Ordering::Acquire)
    }

    /// Attaches `folder` to the Task, `mode`. A Folder it has already
    /// becomes `mode`.
    pub(crate) fn attach_folder(&self, folder: Folder, mode: FolderMode) -> Pending<()> {
        self.enqueue(|reply| Command::AttachFolder {
            folder,
            mode,
            reply,
        })
    }

    /// Makes the Folder attached under one of `candidates`, the Task's own
    /// or its Project's, `mode` for the Task (ADR 0093).
    pub(crate) fn set_folder_mode(
        &self,
        candidates: Vec<PathBuf>,
        mode: FolderMode,
    ) -> Pending<()> {
        self.enqueue(|reply| Command::SetFolderMode {
            candidates,
            mode,
            reply,
        })
    }

    /// Detaches the Task's own Folder attached under one of `candidates`.
    pub(crate) fn detach_folder(&self, candidates: Vec<PathBuf>) -> Pending<()> {
        self.enqueue(|reply| Command::DetachFolder { candidates, reply })
    }

    /// Says where this Machine has the Task's own Folder attached under
    /// one of `candidates`, or with `None` that it has it nowhere.
    pub(crate) fn map_folder(&self, candidates: Vec<PathBuf>, path: Option<Folder>) -> Pending<()> {
        self.enqueue(|reply| Command::MapFolder {
            candidates,
            path,
            reply,
        })
    }

    /// Records `notice` in the Task's history and interrupts its turn: the
    /// kill switch stopped its Computer use.
    pub(crate) fn computer_use_stopped(&self, notice: String) -> Pending<()> {
        self.enqueue(|reply| Command::ComputerUseStopped { notice, reply })
    }

    /// Tells the Task that `project`'s Folders or name changed. A Task in
    /// that Project starts `claude` again before its next message.
    pub(crate) fn project_changed(&self, project: ProjectId) {
        // An actor that has ended starts afresh next time anyway.
        let _ended = self.commands.send(Command::ProjectChanged { project });
    }

    /// Tells the Task that `project`'s linked Ensemblr Projects went from
    /// `before` to `after`. A Task in that Project that reaches less stops
    /// Claude at once; one that reaches more waits for the turn.
    pub(crate) fn project_ensemblr_projects_changed(
        &self,
        project: ProjectId,
        before: Vec<EnsemblrProject>,
        after: Vec<EnsemblrProject>,
    ) {
        // An actor that has ended starts afresh next time anyway.
        let _ended = self.commands.send(Command::ProjectEnsemblrProjectsChanged {
            project,
            before,
            after,
        });
    }

    /// Tells the Task that `project`'s `folder` went from `before` to
    /// `after` (ADR 0093), or was detached with no `after`. A Task in that
    /// Project for which this narrows what it can do stops Claude at once;
    /// one for which it widens waits for the turn.
    ///
    /// An actor that has ended starts afresh next time anyway, so a failed send
    /// is ignored.
    pub(crate) fn project_folder_mode_changed(
        &self,
        project: ProjectId,
        folder: Folder,
        before: FolderMode,
        after: Option<FolderMode>,
    ) {
        let _ended = self.commands.send(Command::ProjectFolderModeChanged {
            project,
            folder,
            before,
            after,
        });
    }

    /// Tells the Task that other Machines wrote `recorded` in it.
    pub(crate) fn remote(&self, recorded: Vec<Recorded>, rebuilt: bool) {
        // An actor that has ended starts afresh from the store next time.
        let _ended = self.commands.send(Command::Remote { recorded, rebuilt });
    }

    /// Tells the Task that the turns other Machines run changed.
    pub(crate) fn turns_changed(&self) {
        // An actor that has ended starts afresh next time anyway.
        let _ended = self.commands.send(Command::TurnsChanged);
    }

    /// Invites the Account with the address `email` into the Task.
    pub(crate) fn invite_collaborator(&self, email: String) -> Pending<()> {
        self.enqueue(|reply| Command::InviteCollaborator { email, reply })
    }

    /// Removes the Collaborator `account` from the Task.
    pub(crate) fn remove_collaborator(&self, account: AccountId) -> Pending<()> {
        self.enqueue(|reply| Command::RemoveCollaborator { account, reply })
    }

    /// Says whether the user types in the Task.
    pub(crate) fn set_typing(&self, typing: bool) -> Pending<()> {
        self.enqueue(|reply| Command::SetTyping { typing, reply })
    }

    /// Tells the Task that someone in another Account, at `email` on
    /// `machine`, types in it, or stopped.
    pub(crate) fn typing(&self, email: String, machine: MachineId, typing: bool) {
        // An actor that has ended has nobody to show it to.
        let _ended = self.commands.send(Command::Typing {
            email,
            machine,
            typing,
        });
    }

    /// Adds `subscriber`, whose client was `showing` that answer when it was
    /// cut off, if any. Returns the state it starts from, which says what became
    /// of that answer.
    pub(crate) fn subscribe(
        &self,
        subscriber: Subscriber,
        showing: Option<AnswerId>,
    ) -> Pending<TaskState> {
        self.enqueue(|reply| Command::Subscribe {
            subscriber,
            showing,
            reply,
        })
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

    fn enqueue<T>(&self, command: impl FnOnce(Reply<T>) -> Command) -> Pending<T> {
        let (reply, answer) = oneshot::channel();
        let answer = self.commands.send(command(reply)).is_ok().then_some(answer);
        Pending {
            answer,
            gone: self.gone.clone(),
        }
    }
}

/// A command's answer, still to come.
#[derive(Debug)]
pub(crate) struct Pending<T> {
    /// `None` when the actor had already ended.
    answer: Option<oneshot::Receiver<Result<T, Failure>>>,
    gone: Gone,
}

impl<T> Pending<T> {
    /// Waits for the actor's answer.
    pub(crate) async fn reply(self) -> Result<T, Failure> {
        let gone = self.ended();
        self.answer().await.unwrap_or_else(|| Err(gone))
    }

    /// What the command fails with if the actor ends without answering it:
    /// [`unknown_task`] once the Task is deleted, [`stopped`] otherwise.
    pub(crate) fn ended(&self) -> Failure {
        self.gone.failure()
    }

    /// Waits for the actor's answer: `None` when the actor ended before it
    /// took the command, so the command never ran.
    pub(crate) async fn answer(self) -> Option<Result<T, Failure>> {
        self.answer?.await.ok()
    }
}

#[cfg(test)]
impl<T> Pending<T> {
    /// A command the actor already answered with `answer`.
    pub(crate) fn answered(answer: Result<T, Failure>) -> Self {
        let (reply, receiver) = oneshot::channel();
        let _taken = reply.send(answer);
        Self {
            answer: Some(receiver),
            gone: Gone {
                task: TaskId::from_uuid(uuid::Uuid::nil()),
                deleted: Arc::default(),
            },
        }
    }

    /// The answer to a command for an actor that had already ended because
    /// the daemon is stopping.
    pub(crate) fn never_taken() -> Self {
        Self {
            answer: None,
            gone: Gone {
                task: TaskId::from_uuid(uuid::Uuid::nil()),
                deleted: Arc::default(),
            },
        }
    }
}

/// What a command that never reached the actor fails with.
pub(crate) fn stopped() -> Failure {
    Failure::new(
        FailureKind::Internal,
        "The Task has stopped because the daemon is shutting down.",
    )
}
