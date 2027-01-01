//! Tasks as clients see them: their summary, their live state and their
//! history.

use std::path::PathBuf;

use concierge_core::{
    AccessLevel, AccountChoice, AccountId, ApprovalMode, AskReason, FailureCause, Grant, Harness,
    MachineId, OutputChange, ProjectId, TaskId, ThinkingLevel,
};
use serde::{Deserialize, Serialize};

use crate::composer::ClaudeOptions;
use crate::ensemblr::EnsemblrProjectInfo;
use crate::network::NoticeRemedy;
use crate::project::FolderPlace;
use crate::question::{AnsweredQuestion, QuestionPrompt};
use crate::wire;

/// A Task as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate fact the wire carries about the Task"
)]
pub struct TaskInfo {
    /// The Task.
    #[serde(with = "wire::id")]
    pub id: TaskId,
    /// Its title, once it has one.
    pub title: Option<String>,
    /// Whether the user archived it.
    pub archived: bool,
    /// Where it sits among the pinned Tasks, the lowest first, or `None`
    /// when it isn't pinned. Only the order means anything: a client sorts
    /// pinned Tasks by it and shows them above the rest.
    pub pinned: Option<i64>,
    /// Where it sits among the unpinned Tasks of its list, the highest
    /// first: when it started or when the user last wrote in it, or where
    /// the user dragged it since, whichever came last. Only the order
    /// means anything.
    pub place: i64,
    /// The Project it belongs to, if any.
    #[serde(with = "wire::optional_id")]
    pub project: Option<ProjectId>,
    /// The Folders attached to the Task itself, without its Project's.
    pub folders: Vec<PathBuf>,
    /// The Folders the Task made read only for itself, its own and its
    /// Project's (ADR 0093). A Folder is read only for the Task when it is
    /// here or its Project's `read_only` names it: the stricter wins.
    pub read_only: Vec<PathBuf>,
    /// Where each of those Folders is on this Machine (ADR 0065), in the
    /// same order.
    pub places: Vec<FolderPlace>,
    /// Its Access level.
    #[serde(with = "wire::access_level")]
    pub access: AccessLevel,
    /// The Grants switched on for it. Every one is permitted by its Access
    /// level.
    #[serde(with = "wire::grants")]
    pub grants: Vec<Grant>,
    /// Its Approval mode.
    #[serde(with = "wire::approval_mode")]
    pub approval_mode: ApprovalMode,
    /// The model picked for it, or `None` for Claude Code's default.
    pub model: Option<String>,
    /// How long Claude thinks in it, or `None` for Claude Code's default.
    #[serde(with = "wire::optional_thinking_level")]
    pub thinking_level: Option<ThinkingLevel>,
    /// The Harness it runs on (ADR 0087).
    #[serde(with = "wire::harness")]
    pub harness: Harness,
    /// Whether this Machine has no install of the Task's Harness. The Task
    /// is read-only here until it is installed: a message to it is refused.
    /// Never set for Claude Code, whose absence has its own setup flow
    /// (ADR 0050).
    pub harness_missing: bool,
    /// Whether [`Request::SetHarness`](crate::Request::SetHarness) can
    /// still move it to another Harness: its conversation hasn't started,
    /// and this Account started it (ADR 0088).
    pub can_change_harness: bool,
    /// Where it lives (ADR 0097): its Account, or This Machine only. For
    /// a Task with no message yet, the Account its first message takes it
    /// to.
    #[serde(with = "wire::account_choice")]
    pub account: AccountChoice,
    /// Whether [`Request::SetAccount`](crate::Request::SetAccount) would
    /// pick another Account for it: before its first message, outside a
    /// Project, in a Task this Machine's Account started.
    pub can_change_account: bool,
    /// What it's doing now.
    pub status: TaskStatus,
    /// When it started, in milliseconds since the Unix epoch.
    pub created: u64,
    /// When anything last happened in it, in milliseconds since the Unix
    /// epoch.
    pub last_activity: u64,
    /// The Ensemblr Projects it linked itself, without its Project's,
    /// which its Project's [`ProjectInfo`](crate::ProjectInfo) lists: it
    /// reaches both, each id once.
    pub ensemblr_projects: Vec<EnsemblrProjectInfo>,
}

/// What a Task is doing now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TaskStatus {
    /// Waiting for the user's next message.
    Idle,
    /// Claude is working on a message.
    Working,
    /// Claude is waiting for the user to answer a permission request.
    AwaitingApproval,
    /// Claude is waiting for the user to answer its Questions.
    AwaitingAnswer,
    /// Another Machine runs a turn in this Task: another of the Account's,
    /// or a Collaborator's. Messages written here wait until it ends.
    Elsewhere {
        /// The name of the Machine that runs it.
        machine: String,
        /// The email address of the Account whose turn it is, when that
        /// isn't this Machine's Account: a Collaborator's turn, or the turn
        /// of the Account that started a Task shared with this one
        /// (ADR 0086).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    /// Claude stopped unexpectedly or couldn't start. The next message
    /// starts it again.
    Failed {
        /// What went wrong, in words a person can act on.
        message: String,
    },
}

impl TaskStatus {
    /// Whether Claude is on a turn: working, or waiting for the user's
    /// approval or answer.
    #[must_use]
    pub const fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Working | Self::AwaitingApproval | Self::AwaitingAnswer
        )
    }

    /// Whether another Machine runs a turn in the Task. This one isn't
    /// busy, but it can't start a turn until the other ends.
    #[must_use]
    pub const fn is_elsewhere(&self) -> bool {
        matches!(self, Self::Elsewhere { .. })
    }

    /// Whether Claude waits for the user: an approval or an answer.
    #[must_use]
    pub const fn awaits_user(&self) -> bool {
        matches!(self, Self::AwaitingApproval | Self::AwaitingAnswer)
    }
}

/// A Task's live state at the moment a client subscribed to it. The
/// updates that follow start from here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskState {
    /// The Task.
    pub task: TaskInfo,
    /// The newest entry in its history at that moment, if it has any. Every
    /// entry up to this one is in [`Request::History`](crate::Request::History);
    /// every later one arrives as an update.
    pub last_entry: Option<EntryId>,
    /// The text of the answer Claude is writing, as far as it got. Later
    /// [`Update::Text`](crate::Update::Text) deltas continue it.
    pub partial: Option<String>,
    /// The answer the request says the client was showing, unless the daemon
    /// started again since, then the one `partial` belongs to, while there is
    /// one. When both are the same it is here once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answer>,
    /// The permission requests waiting for an answer, oldest first.
    pub prompts: Vec<PermissionPrompt>,
    /// The Questions waiting for an answer, oldest first.
    pub questions: Vec<QuestionPrompt>,
    /// The models and slash commands the Task's `claude` offers. Later
    /// [`Update::OptionsChanged`](crate::Update::OptionsChanged) updates
    /// replace it.
    pub options: ClaudeOptions,
    /// How full the Task's context window is, or `None` until its `claude`
    /// has said, which it does with every answer. Later
    /// [`Update::ContextWindowChanged`](crate::Update::ContextWindowChanged) updates
    /// replace it.
    #[serde(default)]
    pub context_window: Option<ContextWindowUsage>,
    /// The Subagents running at that moment, in the order they started.
    /// Later [`Update::SubagentsChanged`](crate::Update::SubagentsChanged)
    /// updates replace it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subagents: Vec<RunningSubagent>,
    /// The messages written here that wait for another Machine's turn in
    /// the Task to end, oldest first. Later
    /// [`Update::HeldChanged`](crate::Update::HeldChanged) updates replace
    /// it.
    pub held: Vec<HeldMessage>,
    /// The changes that widen what the Task can do and wait for the turn
    /// at work to end, oldest first: they are recorded, and its `claude`
    /// takes them when it starts again. Later
    /// [`Update::WaitingChanged`](crate::Update::WaitingChanged) updates
    /// replace it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<WaitingChange>,
    /// Who shares the Task. Later
    /// [`Update::SharingChanged`](crate::Update::SharingChanged) updates
    /// replace it.
    pub sharing: Sharing,
    /// The email addresses of the people in other Accounts typing in the
    /// Task at that moment. Later
    /// [`Update::TypingChanged`](crate::Update::TypingChanged) updates
    /// replace it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub typing: Vec<String>,
}

/// A Subagent at work in a Task: one the Harness's own tool started, or an
/// agent Concierge started on any Harness (ADR 0326).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningSubagent {
    /// The call that started it, which its entries name as
    /// [`Entry::subagent`].
    pub call: String,
    /// Whether [`Request::StopSubagent`](crate::Request::StopSubagent) can
    /// stop it and leave the rest at work.
    pub stoppable: bool,
}

/// The Subagent that asks the user something, for a prompt to name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptAgent {
    /// The call that started it.
    pub call: String,
    /// A few words on its work, when the call gave any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The Harness it runs on.
    #[serde(with = "wire::harness")]
    pub harness: Harness,
}

/// Who shares a Task with whom (ADR 0066, 0086). A Task nobody shares has
/// the default: no other owner, no Collaborators.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sharing {
    /// The email address of the Account that started the Task, when that
    /// isn't this Machine's Account: another Account invited this one.
    /// Only that Account invites and removes Collaborators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// The Collaborators, in the order they were invited.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collaborators: Vec<Collaborator>,
    /// Whether the Account that started the Task removed this Machine's
    /// Account from it. The Task stays as it was then and takes no more
    /// messages.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

impl Sharing {
    /// Whether anyone else is in the Task: it has Collaborators, or
    /// another Account started it.
    #[must_use]
    pub const fn is_shared(&self) -> bool {
        self.owner.is_some() || !self.collaborators.is_empty()
    }

    /// Whether this Machine's Account started the Task, and so may invite
    /// and remove Collaborators.
    #[must_use]
    pub const fn is_owner(&self) -> bool {
        self.owner.is_none()
    }
}

/// An Account invited into a Task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collaborator {
    /// The Account.
    #[serde(with = "wire::id")]
    pub account: AccountId,
    /// Its email address.
    pub email: String,
}

/// A change that widens what a Task can do, recorded while Claude worked
/// in it. The turn finishes as it began, and the change takes effect when
/// the turn and its Subagents are over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum WaitingChange {
    /// The Task moved into this Project.
    Project {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// The Task's Access level went up to this one.
    AccessLevel {
        /// The new level.
        #[serde(with = "wire::access_level")]
        level: AccessLevel,
    },
    /// This Grant was switched on.
    Grant {
        /// The Grant.
        #[serde(with = "wire::grant")]
        grant: Grant,
    },
    /// The Task's Connectors changed, none of them to less than it was.
    Connectors,
    /// A Folder became read and write again (ADR 0093).
    Writable,
}

/// A message written here that waits for another Machine's turn in its
/// Task to end (ADR 0077). The daemon hasn't recorded it yet: it goes out,
/// and into the history, once the turn ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldMessage {
    /// What it says.
    pub text: String,
    /// The files attached to it, as copied into the Task's Scratch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<PathBuf>,
}

/// How full a Task's context window is: how many tokens the conversation
/// takes of how many its model reads (ADR 0042).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextWindowUsage {
    /// The tokens the conversation takes: everything the model read for
    /// Claude's latest answer, or what a compaction left since.
    pub used: u64,
    /// The tokens the model's context window holds.
    pub window: u64,
}

ensemblr_base::id! {
    /// Identifies an answer of Claude's that streams. It is never stored.
    AnswerId
}

/// An answer of Claude's that streamed, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// Which answer it is.
    #[serde(with = "wire::id")]
    pub id: AnswerId,
    /// The entries it became, in order. Empty while it is being written, and
    /// for one cut off before it was complete, which gets none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<EntryId>,
}

/// Identifies an entry in a Task's history: the Machine that wrote it and
/// its number among that Machine's entries (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntryId {
    /// The Machine that wrote it.
    #[serde(with = "wire::id")]
    pub machine: MachineId,
    /// Its number among that Machine's entries.
    pub sequence: u64,
}

/// One thing in a Task's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Which entry it is.
    pub id: EntryId,
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: u64,
    /// What happened.
    pub kind: EntryKind,
    /// The Subagent it is part of, by the call that started it: a message
    /// the Subagent wrote, or a tool call it made or that call's result.
    /// `None` for Claude's own, which include the call that started a
    /// Subagent and the result it ended with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent: Option<String>,
}

/// What a history entry says happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EntryKind {
    /// A message from the user or from Claude.
    Message {
        /// Who wrote it.
        author: Author,
        /// The email address of the Account that sent a user's message,
        /// when that isn't this Machine's Account: a Collaborator, or the
        /// Account that started a Task shared with this one (ADR 0086).
        /// Left out for this Account's own messages and Claude's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sender: Option<String>,
        /// What it says.
        text: String,
        /// The files the user attached, as copied into the Task's Scratch.
        /// Left out when there are none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attachments: Vec<PathBuf>,
        /// The files the user's message mentions with "@" that were there
        /// and the Task reached when it was sent, by their absolute paths.
        /// Left out when there are none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mentions: Vec<PathBuf>,
    },
    /// Claude called a tool.
    ToolCall {
        /// Ties the call to its result.
        call: String,
        /// The tool's name.
        tool: String,
        /// The tool's input, as JSON.
        input: String,
    },
    /// A tool call finished.
    ToolResult {
        /// The call it answers.
        call: String,
        /// What the tool returned.
        output: String,
        /// Whether the tool reported an error, or the call was refused.
        failed: bool,
        /// Whether the call never ran: the user refused it, or a rule did,
        /// such as one of the Task's Access level's. Only a failed call is,
        /// and it isn't a failure of Claude's. Absent from a daemon that
        /// didn't tell the two apart.
        #[serde(default)]
        refused: bool,
        /// Why the agent the call set to work failed, when it did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<EntryCause>,
    },
    /// The Task created or changed a file.
    Output {
        /// The file.
        path: PathBuf,
        /// Whether the Task made the file or changed one that was there.
        #[serde(with = "wire::output_change")]
        change: OutputChange,
        /// Whether it is a Work file, in a hidden folder or one a package
        /// manager fills, rather than an Output the user is shown. Judged
        /// from where the file is as the daemon sends the entry.
        work_file: bool,
    },
    /// The Task started.
    Created,
    /// The Task got a title.
    Renamed {
        /// Its new title.
        title: String,
    },
    /// The Task's Approval mode changed.
    ApprovalModeChanged {
        /// Its Approval mode from now on.
        #[serde(with = "wire::approval_mode")]
        approval_mode: ApprovalMode,
    },
    /// The user picked another model for the Task.
    ModelChanged {
        /// Its model from now on, or `None` for Claude Code's default.
        model: Option<String>,
    },
    /// The user picked another thinking level for the Task.
    ThinkingLevelChanged {
        /// Its thinking level from now on, or `None` for Claude Code's
        /// default.
        #[serde(with = "wire::optional_thinking_level")]
        level: Option<ThinkingLevel>,
    },
    /// The Task's Access level changed. Also what the daemon says when it
    /// can't tell what changed, because the store doesn't hold the Access
    /// the Task had before.
    AccessChanged {
        /// Its Access level from now on.
        #[serde(with = "wire::access_level")]
        access: AccessLevel,
        /// The Grants it holds from now on.
        #[serde(with = "wire::grants")]
        grants: Vec<Grant>,
    },
    /// The user switched Grants on or off for the Task, its Access level
    /// staying as it was. Usually one Grant; more only when two Machines
    /// changed the Task at once.
    GrantsChanged {
        /// The Grants switched on.
        #[serde(with = "wire::grants")]
        switched_on: Vec<Grant>,
        /// The Grants switched off.
        #[serde(with = "wire::grants")]
        switched_off: Vec<Grant>,
    },
    /// A Folder was attached to the Task.
    FolderAttached {
        /// The Folder.
        path: PathBuf,
        /// Whether Claude only reads it (ADR 0093).
        read_only: bool,
    },
    /// The Task made a Folder read only for itself, or read and write
    /// again (ADR 0093).
    FolderModeChanged {
        /// The Folder.
        path: PathBuf,
        /// Whether Claude only reads it from now on, as the Task says.
        read_only: bool,
    },
    /// A Folder was detached from the Task.
    FolderDetached {
        /// The Folder.
        path: PathBuf,
    },
    /// Claude asked the user Questions, and the user answered or declined.
    Questions {
        /// The tool call that asked them, when Claude Code gave its id.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call: Option<String>,
        /// Each Question with its answer, in the order Claude asked them.
        questions: Vec<AnsweredQuestion>,
        /// Whether the user declined to answer them all.
        declined: bool,
    },
    /// A tool call started an agent on a Harness through Concierge, or set
    /// one that had ended to work again (ADR 0326). What the agent writes and
    /// calls names `call` as its [`Entry::subagent`], and its answer is the
    /// call's result.
    AgentStarted {
        /// The call that started it.
        call: String,
        /// The Harness it runs on.
        #[serde(with = "wire::harness")]
        harness: Harness,
        /// The model it was given, or `None` for the Harness's default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// A few words on its work.
        description: String,
    },
    /// The Task stopped to ask the user before a tool call, and the prompt
    /// ended (ADR 0084).
    PermissionAsked {
        /// The tool call it asked about, when Claude Code gave its id.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call: Option<String>,
        /// The tool's name.
        tool: String,
        /// Why Concierge asked.
        #[serde(with = "wire::ask_reason")]
        why: AskReason,
        /// The part of the call that made it ask, as in
        /// [`PermissionPrompt::trigger`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trigger: Option<String>,
        /// For a permanent delete, what deletes: the program, such as `rm`,
        /// or the MCP tool.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deleter: Option<String>,
        /// How it ended.
        resolution: Resolution,
    },
    /// Something the daemon tells the user about the Task, such as an MCP
    /// server that didn't start inside the sandbox.
    Notice {
        /// What it says.
        text: String,
        /// Where it sends the user to deal with it, if anywhere.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        remedy: Option<NoticeRemedy>,
        /// Why the turn failed, when the notice says that one did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<EntryCause>,
    },
    /// What a slash command Claude Code runs itself printed, such as
    /// `/mcp` or `/context`. Not something Claude said.
    CommandOutput {
        /// The command, without the slash, when Claude Code named it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        /// What it printed, usually Markdown.
        text: String,
    },
    /// The user archived the Task.
    Archived,
    /// The user brought the Task back from the archive.
    Unarchived,
}

/// Why a turn, or an agent the Task set to work, failed (ADR 0328).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryCause {
    /// What went wrong, and what the Harness said of it.
    pub cause: FailureCause,
    /// Whether it failed on this Machine, so that what fixes it, such as
    /// signing in, is done here.
    pub here: bool,
}

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    /// The user.
    User,
    /// Claude.
    Claude,
}

/// Where a page of history stops. Pass it back to get the page before.
/// Only the daemon reads what's inside.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HistoryCursor(String);

impl HistoryCursor {
    /// A cursor holding `token`. Only the daemon makes these.
    #[must_use]
    pub const fn new(token: String) -> Self {
        Self(token)
    }

    /// What the cursor holds.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One page of a Task's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryPage {
    /// The entries on this page, newest first.
    pub entries: Vec<Entry>,
    /// Where the next, older page starts, or `None` on the oldest page.
    pub older: Option<HistoryCursor>,
}

/// Claude wants to use a tool and asks the user first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionPrompt {
    /// What to answer it under.
    pub request: String,
    /// The tool's name, such as `Write` or `mcp__server__tool`.
    pub tool: String,
    /// A name for the tool to show the user, when Claude Code gives one.
    pub display_name: Option<String>,
    /// A one-line summary of the call, such as the file it writes.
    pub description: Option<String>,
    /// The arguments Claude wants to call the tool with, as JSON.
    pub input: String,
    /// Why Claude Code asks instead of deciding by itself, with control
    /// characters removed.
    pub reason: Option<String>,
    /// The path that made Claude Code ask, when a path did.
    pub blocked_path: Option<String>,
    /// Why Concierge asks. A client says it in the words of its `Display`
    /// before anything else (ADR 0084).
    #[serde(with = "wire::ask_reason")]
    pub why: AskReason,
    /// The part of the call that made Concierge ask, to quote under the
    /// reason: the delete in a longer command, say, or the Connector's
    /// name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    /// When the prompt offers "Allow for the rest of this Task", what
    /// that answer allows: the deleting program, such as `rm` or
    /// `find -delete`, or the MCP tool. `None` when it isn't offered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_for_task: Option<String>,
    /// The Subagent that asks, or `None` when the Task's own agent does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<PromptAgent>,
}

/// The user's answer to a [`PermissionPrompt`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum PermissionAnswer {
    /// Run the tool.
    Allow,
    /// Run the tool, and let every later delete by the same program or
    /// tool go ahead for the rest of the Task. Only for a prompt with
    /// [`PermissionPrompt::allow_for_task`]; any other prompt refuses it.
    AllowForTask,
    /// Don't run it.
    Deny {
        /// What Claude is told, or a standard refusal when `None`.
        message: Option<String>,
    },
}

/// How a permission request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    /// A client allowed it, or a change of Approval mode let it go ahead.
    Allowed,
    /// A client allowed it for the rest of the Task.
    AllowedForTask,
    /// A client refused it.
    Denied,
    /// Claude Code took it back, or its process ended, before anyone
    /// answered.
    Withdrawn,
}

/// How a turn ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum TurnOutcome {
    /// Claude finished answering.
    Completed,
    /// A client interrupted it.
    Interrupted,
    /// It ended in an error.
    Failed {
        /// What went wrong.
        message: String,
    },
}

/// The notice the daemon records in a Task's history when a turn fails
/// with `message`, just before it sends [`TurnOutcome::Failed`]. A client
/// that says the failure itself compares the two to say it once.
#[must_use]
pub fn turn_failed_notice(message: &str) -> String {
    format!("{TURN_FAILED}{message}")
}

/// How a failed turn's notice starts.
const TURN_FAILED: &str = "The turn failed: ";

/// The message in `notice`, when it is one [`turn_failed_notice`] wrote.
/// History written before causes were kept says only by these words that a
/// turn failed.
#[must_use]
pub fn failed_turn_message(notice: &str) -> Option<&str> {
    notice.strip_prefix(TURN_FAILED)
}
