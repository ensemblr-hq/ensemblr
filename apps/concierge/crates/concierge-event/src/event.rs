//! The events in the log: what they say and how they are identified
//! (ADR 0011).

use std::path::PathBuf;

use concierge_core::{
    Access, AccountChoice, AccountId, ApprovalMode, AskReason, Automation, AutomationId,
    ConnectorChoices, EmailAddress, Folder, FolderMode, Harness, Model, Name, Output, Project,
    ProjectId, Run, RunId, RunOutcome, SessionId, Skill, SkillName, Task, TaskId, ThinkingLevel,
};

use crate::codec::Corrupt;
use crate::{BlobHash, BlobRef, EventId, Hlc, subject};

/// Something that happened. The log is the list of these, and everything
/// else in the store is rebuilt from it.
///
/// An event about a Task, Project or Automation the store doesn't know yet
/// is kept in the log and changes nothing else. Events from another Machine
/// can arrive in any order, so this is not an error.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// A Project changed.
    Project(ProjectEvent),
    /// A Task's settings changed.
    Task(TaskEvent),
    /// Something happened while a Task worked.
    Activity(TaskActivity),
    /// An Automation changed or started a Run.
    Automation(AutomationEvent),
    /// A Concierge Skill changed (ADR 0090).
    Skill(SkillEvent),
    /// A Machine stored files on the Sync server for the others to fetch.
    Files(FilesEvent),
}

/// A change to a Project.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProjectEvent {
    /// The Project was made, with the Folders it starts with.
    Created(Project),
    /// The Project got a new name.
    Renamed {
        /// The Project.
        project: ProjectId,
        /// Its new name.
        name: Name,
    },
    /// A Folder was attached to the Project.
    FolderAttached {
        /// The Project.
        project: ProjectId,
        /// The Folder.
        folder: Folder,
        /// Whether its Tasks may write it (ADR 0093).
        mode: FolderMode,
    },
    /// One of the Project's Folders became read only, or read and write
    /// again (ADR 0093).
    FolderModeChanged {
        /// The Project.
        project: ProjectId,
        /// The Folder, as it was attached.
        folder: Folder,
        /// What it is from now on.
        mode: FolderMode,
    },
    /// A Folder was detached from the Project.
    FolderDetached {
        /// The Project.
        project: ProjectId,
        /// The Folder.
        folder: Folder,
    },
    /// The user put the Project somewhere else in the list.
    Placed {
        /// The Project.
        project: ProjectId,
        /// Where it sits among the Projects the user placed: the lowest
        /// rank first, and every one of them above the Projects never
        /// placed.
        rank: i64,
    },
    /// The user deleted the Project. Its Tasks left it first.
    Deleted {
        /// The Project.
        project: ProjectId,
    },
    /// What the Project says about Connectors changed (ADR 0056).
    ConnectorsChanged {
        /// The Project.
        project: ProjectId,
        /// What it says from now on.
        choices: ConnectorChoices,
    },
    /// The Machine that wrote this event says where one of the Project's
    /// Folders is on it, or that it no longer says (ADR 0065).
    FolderMapped {
        /// The Project.
        project: ProjectId,
        /// The Folder as it was attached: a path on the Machine that
        /// attached it.
        folder: Folder,
        /// Where the Folder is on the Machine that wrote this event, or
        /// `None` to forget the mapping.
        path: Option<Folder>,
    },
}

/// A change to a Task's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TaskEvent {
    /// The Task started.
    Created(Task),
    /// The Task got a title: one Claude Code made for it, one taken from its
    /// first message, or one the user chose.
    Renamed {
        /// The Task.
        task: TaskId,
        /// Its new title.
        title: Name,
    },
    /// The user pinned the Task, or moved it among the pinned Tasks.
    Pinned {
        /// The Task.
        task: TaskId,
        /// Where it sits among the pinned Tasks: the lowest rank first.
        rank: i64,
    },
    /// The user unpinned the Task.
    Unpinned {
        /// The Task.
        task: TaskId,
    },
    /// The user dragged the Task to another place among the unpinned
    /// Tasks of its list.
    Placed {
        /// The Task.
        task: TaskId,
        /// Its place from now on: the highest first. A Task's place is
        /// otherwise when it started or when the user last wrote in it,
        /// as an [`Hlc`] reading, and a drag gives it one between its new
        /// neighbours'.
        place: i64,
    },
    /// The Task moved into a Project, into another one, or out of its
    /// Project. It runs in its new place from its next `claude` on.
    Moved {
        /// The Task.
        task: TaskId,
        /// Its Project from now on, or `None` for none.
        project: Option<ProjectId>,
    },
    /// A Folder was attached to the Task.
    FolderAttached {
        /// The Task.
        task: TaskId,
        /// The Folder.
        folder: Folder,
        /// Whether the Task may write it (ADR 0093).
        mode: FolderMode,
    },
    /// The Task made one of its Folders, or of its Project's, read only for
    /// itself, or read and write again (ADR 0093).
    FolderModeChanged {
        /// The Task.
        task: TaskId,
        /// The Folder, as it was attached.
        folder: Folder,
        /// What the Task says about it from now on. A Project's read-only
        /// Folder stays read only whatever this says.
        mode: FolderMode,
    },
    /// A Folder was detached from the Task.
    FolderDetached {
        /// The Task.
        task: TaskId,
        /// The Folder.
        folder: Folder,
    },
    /// The Machine that wrote this event says where one of the Folders the
    /// Task attached itself is on it, or that it no longer says. Not
    /// activity.
    FolderMapped {
        /// The Task.
        task: TaskId,
        /// The Folder as it was attached: a path on the Machine that
        /// attached it.
        folder: Folder,
        /// Where the Folder is on the Machine that wrote this event, or
        /// `None` to forget the mapping.
        path: Option<Folder>,
    },
    /// The Task's Access level or Grants changed.
    AccessChanged {
        /// The Task.
        task: TaskId,
        /// Its Access level and Grants from now on.
        access: Access,
    },
    /// The Task's Approval mode changed.
    ApprovalModeChanged {
        /// The Task.
        task: TaskId,
        /// Its Approval mode from now on.
        approval_mode: ApprovalMode,
    },
    /// The user picked another model for the Task.
    ModelChanged {
        /// The Task.
        task: TaskId,
        /// Its model from now on, or `None` for Claude Code's default.
        model: Option<Model>,
    },
    /// The Task's thinking level changed.
    ThinkingLevelChanged {
        /// The Task.
        task: TaskId,
        /// Its thinking level from now on, or `None` for Claude Code's
        /// default.
        level: Option<ThinkingLevel>,
    },
    /// The user picked another Harness for the Task before its first
    /// message (ADR 0088). It runs on that Harness from now on, starting on
    /// `model` and `level`, which replace what it had: each Harness offers
    /// its own models. The fold ignores it once the Task's conversation has
    /// started, so a change that crossed the first message on another
    /// Machine changes nothing anywhere.
    HarnessChanged {
        /// The Task.
        task: TaskId,
        /// Its Harness from now on.
        harness: Harness,
        /// Its model from now on, or `None` for the Harness's default.
        model: Option<Model>,
        /// Its thinking level from now on, or `None` for the Harness's
        /// default.
        level: Option<ThinkingLevel>,
    },
    /// The user picked the Account a Task whose conversation hasn't started
    /// goes to with its first message (ADR 0097). Until then the Task stays
    /// on This Machine only; the first message moves it into the picked
    /// Account's stream. The fold ignores it once the conversation has
    /// started, and for a Task in a Project, which goes where its Project
    /// is. Not activity.
    AccountPicked {
        /// The Task.
        task: TaskId,
        /// Where its first message moves it.
        account: AccountChoice,
    },
    /// The Task's Harness started a new session for it: Codex picked the
    /// thread the Task's turns run in (ADR 0087). Not activity.
    SessionStarted {
        /// The Task.
        task: TaskId,
        /// The Harness's session, which the Task resumes from now on.
        session: SessionId,
    },
    /// What the Task says about Connectors changed (ADR 0056). It runs
    /// with them from its next `claude` on.
    ConnectorsChanged {
        /// The Task.
        task: TaskId,
        /// What it says from now on.
        choices: ConnectorChoices,
    },
    /// The user archived the Task.
    Archived {
        /// The Task.
        task: TaskId,
    },
    /// The user brought the archived Task back.
    Unarchived {
        /// The Task.
        task: TaskId,
    },
    /// The user deleted the Task. It leaves every projection, its
    /// Outputs and the search index; its events stay in the log, which
    /// never changes (ADR 0011, 0030).
    Deleted {
        /// The Task.
        task: TaskId,
    },
    /// The Account that started the Task invited another Account on its
    /// Sync server into it as a Collaborator (ADR 0066, 0086). The Sync
    /// server starts passing the Task to the Collaborator's Machines when
    /// it stores this event.
    CollaboratorInvited {
        /// The Task.
        task: TaskId,
        /// The Account invited.
        account: AccountId,
        /// Its email address.
        email: EmailAddress,
        /// The invited Account's public key for Collaborators, in standard
        /// base64, as the Sync server gave it when the invitation was
        /// written (ADR 0098). Every Machine of the Account that started the
        /// Task shows the fingerprint of this one, so a key the server
        /// swaps later shows as changed. `None` in an invitation written
        /// before keys were pinned.
        public_key: Option<String>,
    },
    /// The Account that started the Task removed a Collaborator. The
    /// Collaborator's Machines get the Task's events up to this one, and
    /// none after it.
    CollaboratorRemoved {
        /// The Task.
        task: TaskId,
        /// The Account removed.
        account: AccountId,
        /// Its email address.
        email: EmailAddress,
        /// The epoch the Task's key moves on to, whose key the removal
        /// carries sealed to every Collaborator who stays (ADR 0098). Two
        /// Machines that remove different Collaborators at once name the
        /// same one, so the Task moves on once. `None` in a removal written
        /// before it was named, which moves the key on by one.
        epoch: Option<u32>,
    },
}

/// Something that happened while a Task worked: what was said, what tools
/// did and which files changed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TaskActivity {
    /// A message.
    Message {
        /// The Task.
        task: TaskId,
        /// Who wrote it.
        author: Author,
        /// What it says.
        text: String,
        /// The files the user attached to it, as copied into the Task's
        /// Scratch. Empty for Claude's messages.
        attachments: Vec<PathBuf>,
        /// The files the user's message mentions with "@", as the daemon
        /// resolved them when it was sent: existing files the Task reached,
        /// by their absolute paths (ADR 0059). Empty for Claude's messages.
        mentions: Vec<PathBuf>,
        /// The Subagent that wrote it, by the call that started the
        /// Subagent, or `None` for a message of the user's or Claude's own.
        subagent: Option<String>,
    },
    /// Claude, or a Subagent, called a tool.
    ToolCalled {
        /// The Task.
        task: TaskId,
        /// Ties the call to its result.
        call: String,
        /// The tool's name.
        tool: String,
        /// The tool's input, as the tool takes it.
        input: String,
        /// The Subagent that called it, by the call that started the
        /// Subagent, or `None` for Claude's own call.
        subagent: Option<String>,
    },
    /// A tool call finished. For a call that started a Subagent, the
    /// Subagent finished, with its final answer; one that was stopped gets
    /// none.
    ToolFinished {
        /// The Task.
        task: TaskId,
        /// The call it answers.
        call: String,
        /// What the tool returned.
        output: String,
        /// Whether the tool reported an error.
        failed: bool,
        /// Whether the call never ran: the user refused it, or a rule did,
        /// such as one of its Access level's. Only a failed call is.
        refused: bool,
        /// The Subagent whose call it answers, as in
        /// [`TaskActivity::ToolCalled`].
        subagent: Option<String>,
    },
    /// The Task created or changed a file.
    OutputRecorded {
        /// The Task.
        task: TaskId,
        /// The file.
        output: Output,
    },
    /// Something the daemon tells the user about the Task, such as an MCP
    /// server that didn't start inside the sandbox.
    Notice {
        /// The Task.
        task: TaskId,
        /// What it says.
        text: String,
        /// Where it sends the user to deal with it, if anywhere.
        remedy: Option<NoticeRemedy>,
    },
    /// What a slash command Claude Code runs itself, without the model,
    /// printed, such as `/mcp` or `/context`. Not something Claude said.
    CommandOutput {
        /// The Task.
        task: TaskId,
        /// The command, without the slash, when Claude Code named it.
        command: Option<String>,
        /// What it printed, usually Markdown.
        text: String,
    },
    /// Claude asked the user Questions, and the user answered or declined.
    QuestionsAnswered {
        /// The Task.
        task: TaskId,
        /// The tool call that asked them, when Claude Code gave its id.
        call: Option<String>,
        /// Each Question with its answer, in the order Claude asked them.
        questions: Vec<AnsweredQuestion>,
        /// Whether the user declined to answer them all.
        declined: bool,
    },
    /// The Task stopped to ask the user before a tool call, and the prompt
    /// ended: the user answered it, or it was taken back (ADR 0084).
    PermissionAsked {
        /// The Task.
        task: TaskId,
        /// The tool call it asked about, when Claude Code gave its id.
        call: Option<String>,
        /// The tool's name.
        tool: String,
        /// Why the Task asked.
        reason: AskReason,
        /// The part of the call that made it ask: the delete in a longer
        /// command, say, or the Connector's name.
        trigger: Option<String>,
        /// For a permanent delete, what deletes: the program, such as `rm`
        /// or `find -delete`, or the MCP tool. An answer of
        /// [`PermissionOutcome::AllowedForTask`] lets that go ahead for the
        /// rest of the Task.
        deleter: Option<String>,
        /// How the prompt ended.
        outcome: PermissionOutcome,
        /// The Subagent whose call it asked about, as in
        /// [`TaskActivity::ToolCalled`].
        subagent: Option<String>,
    },
}

/// How a permission prompt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionOutcome {
    /// The user allowed the call, or a change of Approval mode let it go
    /// ahead.
    Allowed,
    /// The user allowed the call, and every later delete by the same
    /// program or tool in the Task.
    AllowedForTask,
    /// The user refused the call.
    Denied,
    /// Nobody answered: Claude Code took the request back, or its turn or
    /// process ended first.
    Withdrawn,
}

/// Where a notice sends the user to deal with what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeRemedy {
    /// Settings' Network section, where the hosts a sandbox reaches are
    /// listed (ADR 0048).
    NetworkSettings {
        /// The hosts the Task's sandbox refused by the time of the notice.
        refused: Vec<String>,
    },
    /// Settings' Connectors section, where every MCP server Claude Code
    /// loads is listed (ADR 0056).
    Connectors {
        /// The Connectors the notice is about.
        connectors: Vec<String>,
    },
    /// A message that picks the turn up again where a change to the Task
    /// stopped it, in what the Task can do now.
    Continue,
}

/// One of Claude's Questions as history keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsweredQuestion {
    /// Its chip label.
    pub header: String,
    /// The whole question.
    pub question: String,
    /// What Claude was told the user answered, or `None` when the user
    /// left it unanswered or declined.
    pub answer: Option<String>,
    /// The note the user added, if any.
    pub notes: Option<String>,
}

/// Who wrote a message in a Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Author {
    /// The user.
    User,
    /// Claude.
    Claude,
}

/// A change to an Automation, or a Run it started.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AutomationEvent {
    /// The Automation was made, or replaced by a new version of itself.
    Saved(Automation),
    /// The Automation was deleted. Its Runs stay.
    Deleted {
        /// The Automation.
        automation: AutomationId,
    },
    /// The user put the Automation somewhere else in the list.
    Placed {
        /// The Automation.
        automation: AutomationId,
        /// Where it sits among the Automations the user placed: the lowest
        /// rank first, and every one of them above the Automations never
        /// placed.
        rank: i64,
    },
    /// What the Automation says about Connectors changed (ADR 0056). Its
    /// Runs follow it from their next `claude` on.
    ConnectorsChanged {
        /// The Automation.
        automation: AutomationId,
        /// What it says from now on.
        choices: ConnectorChoices,
    },
    /// The Automation started a Run. The Run's Task arrives in its own
    /// [`TaskEvent::Created`].
    RunStarted(Run),
    /// The Run ended. The first of these a Run gets is its outcome; later
    /// ones, such as a second recovery pass after a crash, change nothing.
    RunEnded {
        /// The Run.
        run: RunId,
        /// How it ended.
        outcome: RunOutcome,
    },
}

/// A change to a Concierge Skill (ADR 0090).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkillEvent {
    /// The Skill was made, or replaced by a new version of its text.
    Saved(Skill),
    /// The Skill was turned on or off for new Tasks.
    Enabled {
        /// The Skill.
        skill: SkillName,
        /// Whether new Tasks get it from now on.
        enabled: bool,
    },
    /// The Skill was deleted.
    Deleted {
        /// The Skill.
        skill: SkillName,
    },
}

/// What a Machine stored on the Sync server for the others to fetch (ADR
/// 0065). The files themselves are blobs, named by their hash.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FilesEvent {
    /// The files in a Task's Scratch as they stood when a turn ended.
    ScratchStored {
        /// The Task.
        task: TaskId,
        /// The files that are new or changed, or that were removed, since
        /// the last time the Task's Scratch was stored.
        files: Vec<ScratchFile>,
    },
    /// One part of a Task's Claude Code transcript.
    SessionStored {
        /// The Task.
        task: TaskId,
        /// The Claude Code session the transcript belongs to.
        session: SessionId,
        /// Where the part sits in the transcript. Part 0 starts the
        /// transcript over; part n+1 is appended after part n.
        part: u32,
        /// The part's bytes.
        blob: BlobRef,
    },
    /// A file of a Project's Instructions or Memory.
    ProjectFileStored {
        /// The Project.
        project: ProjectId,
        /// The file.
        file: ProjectFile,
        /// What the file holds now.
        content: FileContent,
        /// The version this one was made from, which a 3-way merge of two
        /// edits starts from. `None` for a file made new.
        base: Option<BlobHash>,
    },
}

/// A file in a Task's Scratch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScratchFile {
    /// Where it is, relative to the Scratch.
    pub path: PathBuf,
    /// What it holds.
    pub content: FileContent,
}

/// A file of a Project's Instructions or Memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    /// What the path is relative to.
    pub root: ProjectFileRoot,
    /// Where the file is, relative to its root.
    pub path: PathBuf,
}

/// What a [`ProjectFile`]'s path is relative to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectFileRoot {
    /// The Project's directory, which holds `CLAUDE.md` and
    /// `CLAUDE.conflict-<machine>.md`.
    Directory,
    /// Claude Code's Memory directory for the Project.
    Memory,
}

/// What a stored file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileContent {
    /// The file's bytes are a blob on the Sync server.
    Stored(BlobRef),
    /// The file is over the server's limit and stays on the Machine that
    /// recorded this, which the others show as the place it is.
    TooLarge {
        /// Its length in bytes.
        size: u64,
    },
    /// The file was removed.
    Removed,
}

impl Event {
    /// The Task this event belongs to, if it belongs to one. These events
    /// make up the Task's history.
    #[must_use]
    pub fn task(&self) -> Option<TaskId> {
        match self {
            Self::Task(event) => Some(event.task()),
            Self::Activity(activity) => Some(activity.task()),
            Self::Automation(AutomationEvent::RunStarted(run)) => Some(run.task()),
            Self::Files(
                FilesEvent::ScratchStored { task, .. } | FilesEvent::SessionStored { task, .. },
            ) => Some(*task),
            Self::Project(_) | Self::Automation(_) | Self::Skill(_) | Self::Files(_) => None,
        }
    }

    /// Whether the event is activity in its Task, which moves the Task's
    /// last activity to when it happened: work done in it, and changes to
    /// how it works. Titling, pinning, placing, moving, archiving and
    /// deleting a Task only file it, so the most recently active Task stays
    /// the one last worked in.
    #[must_use]
    pub const fn is_activity(&self) -> bool {
        match self {
            Self::Activity(_) => true,
            Self::Task(event) => !matches!(
                event,
                TaskEvent::Renamed { .. }
                    | TaskEvent::Pinned { .. }
                    | TaskEvent::Unpinned { .. }
                    | TaskEvent::Placed { .. }
                    | TaskEvent::Moved { .. }
                    | TaskEvent::AccountPicked { .. }
                    | TaskEvent::FolderMapped { .. }
                    | TaskEvent::SessionStarted { .. }
                    | TaskEvent::Archived { .. }
                    | TaskEvent::Unarchived { .. }
                    | TaskEvent::Deleted { .. }
            ),
            Self::Project(_) | Self::Automation(_) | Self::Skill(_) | Self::Files(_) => false,
        }
    }

    /// The place in its list the event, recorded `at`, gives its Task:
    /// when the Task started or the user wrote in it, or where the user
    /// dragged it. `None` for an event that leaves the place alone.
    #[must_use]
    pub fn place(&self, at: Hlc) -> Option<i64> {
        match self {
            Self::Task(TaskEvent::Created(_))
            | Self::Activity(TaskActivity::Message {
                author: Author::User,
                ..
            }) => Some(at.to_packed()),
            Self::Task(TaskEvent::Placed { place, .. }) => Some(*place),
            _ => None,
        }
    }
}

impl TaskEvent {
    /// The Task that changed.
    #[must_use]
    pub fn task(&self) -> TaskId {
        match self {
            Self::Created(task) => task.id(),
            Self::Renamed { task, .. }
            | Self::Pinned { task, .. }
            | Self::Unpinned { task }
            | Self::Placed { task, .. }
            | Self::Moved { task, .. }
            | Self::FolderAttached { task, .. }
            | Self::FolderDetached { task, .. }
            | Self::FolderModeChanged { task, .. }
            | Self::FolderMapped { task, .. }
            | Self::AccessChanged { task, .. }
            | Self::ApprovalModeChanged { task, .. }
            | Self::ModelChanged { task, .. }
            | Self::ThinkingLevelChanged { task, .. }
            | Self::HarnessChanged { task, .. }
            | Self::AccountPicked { task, .. }
            | Self::SessionStarted { task, .. }
            | Self::ConnectorsChanged { task, .. }
            | Self::Archived { task }
            | Self::Unarchived { task }
            | Self::Deleted { task }
            | Self::CollaboratorInvited { task, .. }
            | Self::CollaboratorRemoved { task, .. } => *task,
        }
    }

    /// The Access level and Grants the Task has from this event on: the
    /// ones it was created with, or the ones it changed to. `None` for an
    /// event that leaves them alone.
    #[must_use]
    pub fn access(&self) -> Option<Access> {
        match self {
            Self::Created(task) => Some(task.access()),
            Self::AccessChanged { access, .. } => Some(*access),
            _ => None,
        }
    }
}

impl TaskActivity {
    /// The Task it happened in.
    #[must_use]
    pub const fn task(&self) -> TaskId {
        match self {
            Self::Message { task, .. }
            | Self::ToolCalled { task, .. }
            | Self::ToolFinished { task, .. }
            | Self::OutputRecorded { task, .. }
            | Self::Notice { task, .. }
            | Self::CommandOutput { task, .. }
            | Self::QuestionsAnswered { task, .. }
            | Self::PermissionAsked { task, .. } => *task,
        }
    }
}

impl From<ProjectEvent> for Event {
    fn from(event: ProjectEvent) -> Self {
        Self::Project(event)
    }
}

impl From<TaskEvent> for Event {
    fn from(event: TaskEvent) -> Self {
        Self::Task(event)
    }
}

impl From<TaskActivity> for Event {
    fn from(activity: TaskActivity) -> Self {
        Self::Activity(activity)
    }
}

impl From<AutomationEvent> for Event {
    fn from(event: AutomationEvent) -> Self {
        Self::Automation(event)
    }
}

impl From<SkillEvent> for Event {
    fn from(event: SkillEvent) -> Self {
        Self::Skill(event)
    }
}

impl From<FilesEvent> for Event {
    fn from(event: FilesEvent) -> Self {
        Self::Files(event)
    }
}

/// An event as the log holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The event's id.
    pub id: EventId,
    /// When it was written, on the clock that orders the log.
    pub at: Hlc,
    /// What happened.
    pub event: Event,
}

/// An event as it travels between Machines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replicated {
    /// The event's id.
    pub id: EventId,
    /// When it was written, on the clock that orders the log.
    pub at: Hlc,
    /// The Task it belongs to, if it belongs to one (see [`Event::task`]).
    pub task: Option<TaskId>,
    /// The event's JSON exactly as the log holds it, never encoded again, so
    /// every Machine keeps the same bytes.
    pub payload: String,
}

/// The same event in `ensemblr-event`'s envelope, its Task as the subject.
impl From<Replicated> for ensemblr_event::Recorded<String> {
    fn from(event: Replicated) -> Self {
        Self {
            id: event.id,
            at: event.at,
            subject: event.task.map(subject::task),
            payload: event.payload,
        }
    }
}

/// The same event in Concierge's envelope, which can only say it belongs to
/// a Task.
impl TryFrom<ensemblr_event::Recorded<String>> for Replicated {
    type Error = Corrupt;

    fn try_from(event: ensemblr_event::Recorded<String>) -> Result<Self, Corrupt> {
        let task = match event.subject {
            None => None,
            Some(subject) if subject.kind == subject::TASK => Some(TaskId::from_uuid(subject.id)),
            Some(subject) => {
                return Err(Corrupt(format!(
                    "event {} is about a {}, which Concierge's log doesn't keep",
                    event.id, subject.kind
                )));
            }
        };
        Ok(Self {
            id: event.id,
            at: event.at,
            task,
            payload: event.payload,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use concierge_core::{MachineId, TaskId};
    use uuid::Uuid;

    use super::{
        AutomationEvent, Event, FilesEvent, ProjectEvent, Replicated, SkillEvent, TaskActivity,
        TaskEvent,
    };
    use crate::{EventId, Hlc};

    /// Every kind of event, as `group/kind`.
    const KINDS: [&str; 52] = [
        "project/created",
        "project/renamed",
        "project/folder_attached",
        "project/folder_mode_changed",
        "project/folder_detached",
        "project/placed",
        "project/deleted",
        "project/connectors_changed",
        "project/folder_mapped",
        "task/created",
        "task/renamed",
        "task/pinned",
        "task/unpinned",
        "task/placed",
        "task/moved",
        "task/folder_attached",
        "task/folder_mode_changed",
        "task/folder_detached",
        "task/folder_mapped",
        "task/access_changed",
        "task/approval_mode_changed",
        "task/model_changed",
        "task/thinking_level_changed",
        "task/harness_changed",
        "task/account_picked",
        "task/session_started",
        "task/connectors_changed",
        "task/archived",
        "task/unarchived",
        "task/deleted",
        "task/collaborator_invited",
        "task/collaborator_removed",
        "activity/message",
        "activity/tool_called",
        "activity/tool_finished",
        "activity/output_recorded",
        "activity/notice",
        "activity/command_output",
        "activity/questions_answered",
        "activity/permission_asked",
        "automation/saved",
        "automation/deleted",
        "automation/placed",
        "automation/connectors_changed",
        "automation/run_started",
        "automation/run_ended",
        "skill/saved",
        "skill/enabled",
        "skill/deleted",
        "files/scratch_stored",
        "files/session_stored",
        "files/project_file_stored",
    ];

    /// The kind of `event`. With no wildcard arm, a new kind doesn't compile
    /// until it is named here and in [`KINDS`], and
    /// `every_kind_of_event_has_a_fixture` fails until
    /// `tests/support/every_variant.rs` has one of it.
    fn kind(event: &Event) -> &'static str {
        match event {
            Event::Project(event) => project_kind(event),
            Event::Task(event) => task_kind(event),
            Event::Activity(activity) => activity_kind(activity),
            Event::Automation(event) => match event {
                AutomationEvent::Saved(_) => "automation/saved",
                AutomationEvent::Deleted { .. } => "automation/deleted",
                AutomationEvent::Placed { .. } => "automation/placed",
                AutomationEvent::ConnectorsChanged { .. } => "automation/connectors_changed",
                AutomationEvent::RunStarted(_) => "automation/run_started",
                AutomationEvent::RunEnded { .. } => "automation/run_ended",
            },
            Event::Skill(event) => match event {
                SkillEvent::Saved(_) => "skill/saved",
                SkillEvent::Enabled { .. } => "skill/enabled",
                SkillEvent::Deleted { .. } => "skill/deleted",
            },
            Event::Files(event) => match event {
                FilesEvent::ScratchStored { .. } => "files/scratch_stored",
                FilesEvent::SessionStored { .. } => "files/session_stored",
                FilesEvent::ProjectFileStored { .. } => "files/project_file_stored",
            },
        }
    }

    const fn project_kind(event: &ProjectEvent) -> &'static str {
        match event {
            ProjectEvent::Created(_) => "project/created",
            ProjectEvent::Renamed { .. } => "project/renamed",
            ProjectEvent::FolderAttached { .. } => "project/folder_attached",
            ProjectEvent::FolderModeChanged { .. } => "project/folder_mode_changed",
            ProjectEvent::FolderDetached { .. } => "project/folder_detached",
            ProjectEvent::Placed { .. } => "project/placed",
            ProjectEvent::Deleted { .. } => "project/deleted",
            ProjectEvent::ConnectorsChanged { .. } => "project/connectors_changed",
            ProjectEvent::FolderMapped { .. } => "project/folder_mapped",
        }
    }

    const fn task_kind(event: &TaskEvent) -> &'static str {
        match event {
            TaskEvent::Created(_) => "task/created",
            TaskEvent::Renamed { .. } => "task/renamed",
            TaskEvent::Pinned { .. } => "task/pinned",
            TaskEvent::Unpinned { .. } => "task/unpinned",
            TaskEvent::Placed { .. } => "task/placed",
            TaskEvent::Moved { .. } => "task/moved",
            TaskEvent::FolderAttached { .. } => "task/folder_attached",
            TaskEvent::FolderModeChanged { .. } => "task/folder_mode_changed",
            TaskEvent::FolderDetached { .. } => "task/folder_detached",
            TaskEvent::FolderMapped { .. } => "task/folder_mapped",
            TaskEvent::AccessChanged { .. } => "task/access_changed",
            TaskEvent::ApprovalModeChanged { .. } => "task/approval_mode_changed",
            TaskEvent::ModelChanged { .. } => "task/model_changed",
            TaskEvent::ThinkingLevelChanged { .. } => "task/thinking_level_changed",
            TaskEvent::HarnessChanged { .. } => "task/harness_changed",
            TaskEvent::AccountPicked { .. } => "task/account_picked",
            TaskEvent::SessionStarted { .. } => "task/session_started",
            TaskEvent::ConnectorsChanged { .. } => "task/connectors_changed",
            TaskEvent::Archived { .. } => "task/archived",
            TaskEvent::Unarchived { .. } => "task/unarchived",
            TaskEvent::Deleted { .. } => "task/deleted",
            TaskEvent::CollaboratorInvited { .. } => "task/collaborator_invited",
            TaskEvent::CollaboratorRemoved { .. } => "task/collaborator_removed",
        }
    }

    const fn activity_kind(activity: &TaskActivity) -> &'static str {
        match activity {
            TaskActivity::Message { .. } => "activity/message",
            TaskActivity::ToolCalled { .. } => "activity/tool_called",
            TaskActivity::ToolFinished { .. } => "activity/tool_finished",
            TaskActivity::OutputRecorded { .. } => "activity/output_recorded",
            TaskActivity::Notice { .. } => "activity/notice",
            TaskActivity::CommandOutput { .. } => "activity/command_output",
            TaskActivity::QuestionsAnswered { .. } => "activity/questions_answered",
            TaskActivity::PermissionAsked { .. } => "activity/permission_asked",
        }
    }

    #[test]
    fn concierges_envelope_keeps_only_a_task_as_its_subject() {
        let id = EventId {
            machine: MachineId::from_uuid(Uuid::from_u128(1)),
            sequence: 2,
        };
        let task = TaskId::from_uuid(Uuid::from_u128(3));
        let replicated = Replicated {
            id,
            at: Hlc::new(4, 0),
            task: Some(task),
            payload: "{}".to_owned(),
        };
        let shared = ensemblr_event::Recorded::from(replicated.clone());
        let elsewhere = ensemblr_event::Recorded {
            subject: Some(ensemblr_event::Subject {
                kind: ensemblr_event::SubjectKind::new("concierge/project"),
                id: Uuid::from_u128(5),
            }),
            ..shared.clone()
        };

        assert_eq!(shared.subject, Some(crate::subject::task(task)));
        assert_eq!(Replicated::try_from(shared), Ok(replicated));
        assert!(Replicated::try_from(elsewhere).is_err());
    }

    #[test]
    fn every_kind_of_event_has_a_fixture() {
        let fixtures: BTreeSet<&str> = crate::every_variant::every_variant()
            .iter()
            .map(|(_, event)| kind(event))
            .collect();

        assert_eq!(fixtures, KINDS.into_iter().collect());
    }
}
