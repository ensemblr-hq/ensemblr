//! What a client can ask the daemon for.

use std::path::PathBuf;

use concierge_core::{
    AccessLevel, AccountChoice, AccountId, ApprovalMode, AutomationId, Grant, Harness, MachineId,
    ProjectId, TaskId, ThinkingLevel,
};
use serde::{Deserialize, Serialize};

use crate::automation::AutomationSpec;
use crate::connector::{ConnectorChangeSpec, ConnectorScope};
use crate::defaults::NewTaskDefaults;
use crate::message::RequestId;
use crate::network::ServerHosts;
use crate::project::FolderTarget;
use crate::question::QuestionAnswer;
use crate::task::{HistoryCursor, PermissionAnswer};
use crate::wire;

/// What a client can ask the daemon for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Inspect or control local application updates.
    Updates(ensemblr_base::update::UpdateRequest),
    /// Every Task, the most recently active first. Answered with
    /// [`Response::Tasks`](crate::Response::Tasks).
    ListTasks {
        /// Whether to include archived Tasks.
        #[serde(default)]
        archived: bool,
    },
    /// Starts a new Task. Answered with [`Response::Task`](crate::Response::Task).
    CreateTask(crate::NewTask),
    /// Attaches a Folder to a Task. Its `claude` picks the Folder up from
    /// the next message on.
    AttachFolder {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The Folder, as an absolute path to a directory.
        path: PathBuf,
        /// Whether Claude only reads it (ADR 0093). When absent, it reads
        /// and writes it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        read_only: bool,
    },
    /// Detaches a Folder from a Task. A Folder its Project shares stays in
    /// reach.
    DetachFolder {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The Folder, as it was attached.
        path: PathBuf,
    },
    /// The files a Task created or changed, by path. Answered with
    /// [`Response::Outputs`](crate::Response::Outputs).
    Outputs {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Makes sure a Task's Scratch, and its Project's directory when it is
    /// in a Project, exist and says where they are, so the client can open
    /// them in the file manager. Answered with
    /// [`Response::TaskDirectories`](crate::Response::TaskDirectories).
    TaskDirectories {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Every Project, by name. Answered with [`Response::Projects`](crate::Response::Projects).
    ListProjects,
    /// Makes a Project. Answered with [`Response::Project`](crate::Response::Project).
    CreateProject {
        /// Its name.
        name: String,
        /// The Folders it starts with, as absolute paths.
        #[serde(default)]
        folders: Vec<PathBuf>,
        /// Those of `folders` its Tasks only read (ADR 0093).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        read_only: Vec<PathBuf>,
        /// Its Account, or `None` for the Default Account (ADR 0097).
        #[serde(default, with = "wire::optional_account_choice")]
        account: Option<AccountChoice>,
    },
    /// Renames a Project. Its directory, and so its Memory, stays where it
    /// is. Answered with [`Response::Project`](crate::Response::Project).
    RenameProject {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// Its new name.
        name: String,
    },
    /// Puts a Project just above `before` in the list of Projects, or below
    /// all of them when `before` is `None` or isn't a Project. Answered
    /// with [`Response::Done`](crate::Response::Done); the next
    /// [`Request::ListProjects`] lists them in the new order.
    PlaceProject {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The Project it goes above.
        #[serde(default, with = "wire::optional_id")]
        before: Option<ProjectId>,
    },
    /// Deletes a Project. Every Task in it, archived ones too, leaves it
    /// first, as [`Request::MoveTask`] to no Project would, and stays. Its
    /// directory goes, and its Instructions with it. Refused with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// while an Automation runs in the Project. Answered with
    /// [`Response::Done`](crate::Response::Done).
    DeleteProject {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// Attaches a Folder to a Project, so every Task in it gets the Folder.
    /// Answered with [`Response::Project`](crate::Response::Project).
    AttachProjectFolder {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The Folder, as an absolute path to a directory.
        path: PathBuf,
        /// Whether its Tasks only read it (ADR 0093). When absent, they
        /// read and write it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        read_only: bool,
    },
    /// Detaches a Folder from a Project. Answered with
    /// [`Response::Project`](crate::Response::Project).
    DetachProjectFolder {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The Folder, as it was attached.
        path: PathBuf,
    },
    /// Makes sure a Project's Instructions file exists and says where it
    /// is, so the client can open it in the user's editor. Answered with
    /// [`Response::Instructions`](crate::Response::Instructions).
    OpenInstructions {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// The start of a Project's Instructions, for a preview. Makes no
    /// file. Answered with
    /// [`Response::InstructionsPreview`](crate::Response::InstructionsPreview).
    PreviewInstructions {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// The files in a Project's Memory. Answered with
    /// [`Response::Memory`](crate::Response::Memory).
    ProjectMemory {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// What one file of a Project's Memory holds. Answered with
    /// [`Response::MemoryText`](crate::Response::MemoryText).
    ReadMemoryFile {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The file's name, such as `MEMORY.md` or `tone.md`.
        name: String,
    },
    /// Writes one file of a Project's Memory, making it if it isn't there.
    /// It syncs like any change a Task makes there. Answered with
    /// [`Response::Memory`](crate::Response::Memory).
    WriteMemoryFile {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The file's name.
        name: String,
        /// What it holds from now on.
        text: String,
    },
    /// Deletes one file of a Project's Memory, and the lines of its index
    /// that link to it. Answered with
    /// [`Response::Memory`](crate::Response::Memory).
    DeleteMemoryFile {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The file's name.
        name: String,
    },
    /// Concierge Skills and each installed Harness's own. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    ListSkills,
    /// The whole `SKILL.md` of a Concierge Skill. Answered with
    /// [`Response::SkillText`](crate::Response::SkillText).
    ReadSkill {
        /// The Skill's name.
        name: String,
    },
    /// Keeps a Concierge Skill, named by the `name:` in its front matter:
    /// a new one starts on. With `previous` naming another Skill, it
    /// replaces that one, renamed. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    SaveSkill {
        /// The Skill this edits: its own name to save it again, another to
        /// rename it. `None` makes a new Skill, refused when one is already
        /// called what `text` names.
        #[serde(default)]
        previous: Option<String>,
        /// The whole `SKILL.md`.
        text: String,
        /// A new Skill's Account, or `None` for the Default Account.
        #[serde(default, with = "wire::optional_account_choice")]
        account: Option<AccountChoice>,
    },
    /// Turns a Concierge Skill on or off for new Tasks. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    SetSkillEnabled {
        /// The Skill's name.
        name: String,
        /// Whether new Tasks get it.
        enabled: bool,
    },
    /// Deletes a Concierge Skill on every Machine. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    DeleteSkill {
        /// The Skill's name.
        name: String,
    },
    /// The Outputs of every Task in a Project, archived ones included,
    /// each with its Task, the most recently changed first. Work files and
    /// files gone since are left out (ADR 0057). Answered with
    /// [`Response::ProjectOutputs`](crate::Response::ProjectOutputs).
    ProjectOutputs {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// Every Automation: the ones the user placed in the order they placed
    /// them, then the rest by name. Answered with
    /// [`Response::Automations`](crate::Response::Automations).
    ListAutomations,
    /// Makes an Automation, running on this Machine unless the spec says
    /// otherwise and, for a webhook Trigger, with a secret of the daemon's
    /// making. Answered with
    /// [`Response::Automation`](crate::Response::Automation).
    CreateAutomation {
        /// What the user chose.
        spec: AutomationSpec,
        /// What the Automation says about Connectors from the start, as
        /// changes to nothing, saved in the same write as the Automation so
        /// that no Run starts without them (ADR 0056). `None` says nothing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        connectors: Option<Vec<ConnectorChangeSpec>>,
        /// Its Account outside a Project, `None` for the Default Account.
        #[serde(default, with = "wire::optional_account_choice")]
        account: Option<AccountChoice>,
    },
    /// Replaces what the user edits in an Automation. A webhook keeps its
    /// secret unless the Trigger changed kind. Answered with
    /// [`Response::Automation`](crate::Response::Automation).
    UpdateAutomation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
        /// What it becomes.
        spec: AutomationSpec,
        /// Everything the Automation says about Connectors from now on, as
        /// changes to nothing, saved in the same write as the rest
        /// (ADR 0056). `None` leaves what it says as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        connectors: Option<Vec<ConnectorChangeSpec>>,
    },
    /// Turns an Automation on or off. A turned-off Automation's Trigger
    /// starts no Runs; "Run now" still does. Turning one back on doesn't
    /// catch up on the Runs its schedule missed. Answered with
    /// [`Response::Automation`](crate::Response::Automation).
    SetAutomationEnabled {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
        /// Whether it is turned on from now on.
        enabled: bool,
    },
    /// Puts an Automation just above `before` in the list of Automations,
    /// or below all of them when `before` is `None` or isn't an
    /// Automation. Answered with [`Response::Done`](crate::Response::Done);
    /// the next [`Request::ListAutomations`] lists them in the new order.
    PlaceAutomation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
        /// The Automation it goes above.
        #[serde(default, with = "wire::optional_id")]
        before: Option<AutomationId>,
    },
    /// Deletes an Automation. Its Runs, and the Tasks they are, stay.
    DeleteAutomation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// Makes up a new secret for an Automation's webhook, so the old one
    /// stops working. Answered with [`Response::Automation`](crate::Response::Automation).
    RotateWebhookSecret {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// An Automation's latest Runs, newest first. Answered with
    /// [`Response::Runs`](crate::Response::Runs).
    AutomationRuns {
        /// The Automation. It may be deleted: its Runs stay.
        #[serde(with = "wire::id")]
        automation: AutomationId,
        /// The most Runs to return. The daemon caps it.
        limit: u32,
    },
    /// The Run a Task is, if an Automation started it. Answered with
    /// [`Response::RunOfTask`](crate::Response::RunOfTask). The Task may be
    /// deleted: the Run stays.
    RunOfTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// "Run now": starts a Run of an Automation, whatever its Trigger is.
    /// Answered with [`Response::Run`](crate::Response::Run) once the Run's Task has the prompt.
    RunAutomationNow {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// The terminal-command Trigger, `concierge run <automation>`: starts a
    /// Run of an Automation whose Trigger is the terminal command, and
    /// refuses any other. Answered with [`Response::Run`](crate::Response::Run).
    TriggerAutomation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// Sends the user's next message to a Task. Answered with
    /// [`Response::Done`](crate::Response::Done) once the message is in the Task's history.
    SendMessage {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The message.
        text: String,
        /// Files to attach, as absolute paths to regular files. The daemon
        /// copies each into the Task's Scratch, so Claude can read it at
        /// every Access level, and tells Claude where the copies are. At
        /// most 20, each at most 50 MB; a file that can't be copied fails
        /// the request and sends nothing.
        #[serde(default)]
        attachments: Vec<PathBuf>,
        /// Sends the message although the Task has Folders this Machine
        /// hasn't mapped, which Claude then doesn't reach. When `false`
        /// and there are any, the request fails with
        /// [`FailureKind::UnmappedFolders`](crate::FailureKind::UnmappedFolders)
        /// and sends nothing.
        #[serde(default)]
        without_unmapped: bool,
    },
    /// Makes a Folder read only, or read and write again (ADR 0093).
    /// For a Project, one of its Folders, for all its Tasks. For a Task,
    /// one of its own or of its Project's, for that Task alone: a Task
    /// can't make a Folder its Project keeps read only writable, which
    /// fails with [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest).
    /// Read only takes effect at once and stops a turn in progress; read
    /// and write waits for the turn to end (ADR 0083). Answered with
    /// [`Response::Done`](crate::Response::Done).
    SetFolderMode {
        /// What says it: the Project or the Task.
        target: FolderTarget,
        /// The Folder as it was attached.
        folder: PathBuf,
        /// Whether Claude only reads it from now on.
        read_only: bool,
    },
    /// Says where one of a Project's Folders, or of a Task's own, is on
    /// this Machine, or forgets where with `None` (ADR 0065). Answered with
    /// [`Response::Done`](crate::Response::Done).
    MapFolder {
        /// What the Folder belongs to.
        target: FolderTarget,
        /// The Folder as it was attached.
        folder: PathBuf,
        /// Where it is on this Machine, as an absolute path to a
        /// directory, or `None` to forget the mapping.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    /// Picks the model a Task runs on from its next turn, or Claude Code's
    /// default with `None`. Answered with [`Response::Done`](crate::Response::Done).
    SetModel {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// A [`ModelOption::value`](crate::ModelOption::value), or `None`
        /// for the default.
        model: Option<String>,
    },
    /// Picks the Task's thinking level from its next turn, or Claude Code's
    /// default with `None`. Answered with [`Response::Done`](crate::Response::Done).
    ///
    /// Any level is taken. The Task's `claude` gets the closest one its
    /// model offers, by the model's
    /// [`ModelOption::thinking_levels`](crate::ModelOption::thinking_levels),
    /// so a UI offers only those.
    SetThinkingLevel {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Claude Code's word for the level, `low` to `max`, or `null` for
        /// the default.
        #[serde(default, with = "wire::optional_thinking_level")]
        level: Option<ThinkingLevel>,
    },
    /// Moves a Task to another Harness before its first message
    /// (ADR 0088), on the model and thinking level a new Task on that
    /// Harness starts with. Answered with [`Response::Done`](crate::Response::Done).
    ///
    /// Refused with [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// once [`TaskInfo::can_change_harness`](crate::TaskInfo::can_change_harness)
    /// is `false`, for a Harness that isn't installed, and in a Task another
    /// Account started.
    SetHarness {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The Harness's word: `claude-code`, `codex` or `pi`.
        #[serde(with = "wire::harness")]
        harness: Harness,
    },
    /// Picks the Account a Task goes to with its first message, until
    /// [`TaskInfo::can_change_account`](crate::TaskInfo::can_change_account)
    /// says no (ADR 0097). Answered with [`Response::Done`](crate::Response::Done).
    SetAccount {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// `this-machine` or an Account's id.
        #[serde(with = "wire::account_choice")]
        account: AccountChoice,
    },
    /// Moves a thing to another Account and removes it from the first
    /// server for good (ADR 0097). Answered with [`Response::Done`](crate::Response::Done).
    MoveToAccount(crate::AccountMove),
    /// Which of `paths` a message in `task` takes from another Account's
    /// things (ADR 0097). Answered with [`Response::AccountReach`](crate::Response::AccountReach).
    AccountReach {
        /// The Task the message is for.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The Mentions' and Attachments' paths.
        paths: Vec<PathBuf>,
    },
    /// The files a Task reaches whose path matches `query`, for "@".
    /// Answered with [`Response::Files`](crate::Response::Files).
    ///
    /// Matching is fuzzy: the query's characters in order, file names
    /// first. An empty query lists the Task's Outputs, newest first, then
    /// what is near the top of the places it reaches.
    FindFiles {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// What the user typed after "@".
        query: String,
        /// The most matches to return. The daemon caps it.
        limit: u32,
    },
    /// Stops the turn a Task is working on.
    Interrupt {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Answers one of a Task's permission requests.
    AnswerPermission {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The request, from [`PermissionPrompt::request`].
        request: String,
        /// The answer.
        answer: PermissionAnswer,
    },
    /// Answers, or declines, Questions a Task's Claude asked.
    AnswerQuestion {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The request, from [`QuestionPrompt::request`](crate::QuestionPrompt::request).
        request: String,
        /// The answer.
        answer: QuestionAnswer,
    },
    /// Changes a Task's Approval mode.
    SetApprovalMode {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Its Approval mode from now on.
        #[serde(with = "wire::approval_mode")]
        approval_mode: ApprovalMode,
    },
    /// Changes a Task's Access level. Its `claude` stops, winding down a
    /// turn in progress, and the next message starts it again at the new
    /// level, resuming the same Claude Code session.
    SetAccessLevel {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Its Access level from now on.
        #[serde(with = "wire::access_level")]
        access: AccessLevel,
    },
    /// Switches a Grant on or off for a Task. Like an Access level change,
    /// its `claude` stops, winding down a turn in progress, and the next
    /// message starts it again with the new Grants. Switching on a Grant the
    /// Task's Access level doesn't permit fails with
    /// [`FailureKind::GrantNeedsHigherAccess`].
    SetGrant {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The Grant.
        #[serde(with = "wire::grant")]
        grant: Grant,
        /// Whether it is on from now on.
        enabled: bool,
    },
    /// Gives a Task the title the user chose. A title Claude Code is still
    /// making for it no longer replaces it. Answered with
    /// [`Response::Done`](crate::Response::Done).
    RenameTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Its title from now on: at most 200 characters, not blank.
        title: String,
    },
    /// Pins a Task, or moves a pinned one, so it sits just above `before`
    /// among the pinned Tasks, or below all of them when `before` is
    /// `None` or isn't pinned. Answered with
    /// [`Response::Done`](crate::Response::Done).
    PinTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The pinned Task it goes above.
        #[serde(default, with = "wire::optional_id")]
        before: Option<TaskId>,
    },
    /// Unpins a Task. Answered with [`Response::Done`](crate::Response::Done),
    /// whether or not it was pinned.
    UnpinTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Puts a Task just above `next_to` among the unpinned Tasks of
    /// `next_to`'s list, or just below it with `below`. The list is the
    /// Tasks of `next_to`'s Project, or those in none. On the way the Task
    /// is unpinned, and moves into `next_to`'s Project or out of its own
    /// as [`Request::MoveTask`] would. Refused with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// when `next_to` is pinned or archived. Answered with
    /// [`Response::Done`](crate::Response::Done).
    PlaceTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The unpinned Task it goes next to.
        #[serde(with = "wire::id")]
        next_to: TaskId,
        /// Whether it goes below `next_to` rather than above.
        #[serde(default)]
        below: bool,
    },
    /// Moves a Task into a Project, into another one, or out of its Project
    /// with `None`. Like an Access level change, its `claude` stops,
    /// winding down a turn in progress, and the next message starts it
    /// again in the new place, resuming the same Claude Code session. The
    /// Task gets the new Project's Folders, Instructions and Memory and
    /// keeps its own Folders. Answered with
    /// [`Response::Done`](crate::Response::Done).
    MoveTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Its Project from now on.
        #[serde(default, with = "wire::optional_id")]
        project: Option<ProjectId>,
    },
    /// Invites the Account with the email address `email`, on this
    /// Machine's Sync server, into a Task as a Collaborator (ADR 0066,
    /// 0086). Only for a Task outside every Project that this Machine's
    /// Account started. The daemon finds the Account on the server, then
    /// records the invitation in the Task's history; the Collaborator's
    /// Machines get the Task once the server has that event. Answered with
    /// [`Response::Done`](crate::Response::Done), or a failure saying why:
    /// not signed in, the server can't be reached, no Account has that
    /// address, it is this Account's own, the Task is in a Project, or
    /// another Account started it.
    InviteCollaborator {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The address to invite, as the user typed it.
        email: String,
    },
    /// Removes a Collaborator from a Task this Machine's Account started.
    /// Their Machines get the Task's events up to the removal and none
    /// after; what they already have stays there. Answered with
    /// [`Response::Done`](crate::Response::Done).
    RemoveCollaborator {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The Collaborator's Account.
        #[serde(with = "wire::id")]
        account: AccountId,
    },
    /// Publishes a Task on this Machine's Sync server (ADR 0095): a new
    /// Published copy of its history as it stands now and of its Outputs
    /// in the Scratch, at a new address. Answered with
    /// [`Response::PublishedCopies`](crate::Response::PublishedCopies), the
    /// Task's copies afterwards, the new one first; or a failure saying
    /// why: not signed in, the server can't be reached, it turns
    /// publishing off, or the copy is too large.
    Publish {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// This Account's Published copies of a Task, newest first. Answered
    /// with [`Response::PublishedCopies`](crate::Response::PublishedCopies),
    /// empty on a Machine that isn't signed in.
    PublishedCopies {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Removes one of a Task's Published copies, and its files, from the
    /// server. Answered with
    /// [`Response::PublishedCopies`](crate::Response::PublishedCopies), the
    /// copies left.
    Unpublish {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The copy's id.
        id: String,
    },
    /// Removes a deleted Task from this Machine's Sync server for good
    /// (ADR 0079, 0095): its events there become tombstones, its blobs and
    /// Published copies go, and every Machine of the Account drops its own
    /// copy when it next syncs. This Machine drops its own at once.
    /// Answered with [`Response::Done`](crate::Response::Done), or a
    /// failure: the Task isn't deleted, this Machine isn't signed in, the
    /// server can't be reached, or another Account started the Task.
    RemoveFromServer {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Says whether the user is typing a message in a Task, for the people
    /// in the other Accounts that share it. A client sends `true` while the
    /// text changes, at most every few seconds, and `false` once the
    /// composer is empty or the message went. Answered with
    /// [`Response::Done`](crate::Response::Done); in a Task nobody shares,
    /// or on a Machine that isn't signed in, it does nothing.
    SetTyping {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Whether the user is typing.
        typing: bool,
    },
    /// Archives a Task, stopping its `claude` if it runs.
    Archive {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Brings a Task back from the archive.
    Unarchive {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Deletes a Task, stopping its `claude` if it runs. It leaves the Task
    /// list, search and every other answer but
    /// [`Request::Storage`] and Run history. Its Scratch and its Claude
    /// Code session go to the trash, and so do the Outputs `trash` names
    /// (ADR 0051). Its subscribers and the Task list's get
    /// [`Update::TaskDeleted`](crate::Update::TaskDeleted). Answered with
    /// [`Response::Done`](crate::Response::Done).
    DeleteTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Files the Task created outside its Scratch to move to the trash
        /// with it, as the user picked them one by one. Any other path,
        /// a file it only changed included, stays where it is.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        trash: Vec<PathBuf>,
    },
    /// A page of a Task's history. Answered with [`Response::History`](crate::Response::History).
    History {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// Where the page ends: the `older` cursor of the page after it, or
        /// `None` for the newest page.
        before: Option<HistoryCursor>,
        /// The most entries the page may hold. The daemon caps it.
        limit: u32,
    },
    /// Subscribes to one Task. Answered with [`Response::TaskSubscribed`](crate::Response::TaskSubscribed),
    /// then every change arrives as an [`Update`] under this request's id.
    SubscribeTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Subscribes to the list of Tasks. Answered with
    /// [`Response::TaskListSubscribed`](crate::Response::TaskListSubscribed), then every Task that changes
    /// arrives as an [`Update::TaskChanged`] under this request's id.
    SubscribeTaskList,
    /// Searches every Task's history. Answered with
    /// [`Response::SearchResults`](crate::Response::SearchResults).
    Search {
        /// What to look for, as the user typed it.
        query: String,
        /// The most hits to return. The daemon caps it.
        limit: u32,
    },
    /// Asks whether the user's `claude`, `codex` and `pi` can run Tasks:
    /// whether each is installed, recent enough and signed in. A daemon that
    /// started without one looks for it again. Answered with
    /// [`Response::Setup`](crate::Response::Setup).
    CheckSetup,
    /// Runs a fix for a Harness: its Install, or its Sign-in, or stops one
    /// (ADR 0199). [`Request::CheckSetup`] says how it goes. Answered with
    /// [`Response::Done`](crate::Response::Done) once it has started or
    /// stopped, whether or not one was running.
    FixHarness(crate::HarnessFix),
    /// Every Account this Machine is signed in to, each server asked for its
    /// Machines now, and the sign-in on its way (ADR 0097). A server that
    /// says this Machine was signed out signs it out of that Account here.
    /// Answered with [`Response::Accounts`](crate::Response::Accounts).
    Accounts,
    /// Has the Sync server at `server` mail a sign-in code to `email`, for
    /// one more Account; signing in with it makes the Account when the
    /// address has none (ADR 0065). It replaces a code already waiting.
    /// `server` is an `https://` address, or `http://` on loopback. Fails with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// when this Machine is signed in to an Account on that server already
    /// (one per server, ADR 0097), or `server` or `email` can't be one, and
    /// with [`FailureKind::SyncServer`](crate::FailureKind::SyncServer)
    /// when the server refuses or can't be reached. Answered with
    /// [`Response::Accounts`](crate::Response::Accounts), holding the code
    /// that is on its way.
    SendAccountCode {
        /// The Sync server's address.
        server: String,
        /// The address the Account is known by.
        email: String,
    },
    /// Signs this Machine in with the code the server mailed. A wrong code
    /// leaves the code waiting; an expired one, or one tried too often,
    /// doesn't, and leaves a notice: read [`Request::Accounts`] after a
    /// failure. A wrong code fails with
    /// [`FailureKind::WrongCode`](crate::FailureKind::WrongCode), so the
    /// code can be typed again. Fails with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// when no code is waiting or `code` isn't six digits, and with
    /// [`FailureKind::SyncServer`](crate::FailureKind::SyncServer) when
    /// the server refuses or can't be reached. Answered with
    /// [`Response::Accounts`](crate::Response::Accounts).
    SignInAccount {
        /// The six digits from the email.
        code: String,
    },
    /// Forgets the code that is waiting, if one is. Answered with
    /// [`Response::Accounts`](crate::Response::Accounts).
    CancelAccountSignIn,
    /// Signs this Machine out of `account`, on its server and here, and
    /// removes the Account's Projects, Tasks, Automations and Skills from
    /// this Machine (ADR 0097). A server that can't be reached leaves the
    /// Machine signed in and fails with
    /// [`FailureKind::SyncServer`](crate::FailureKind::SyncServer), since
    /// it would refuse this Machine's next sign-in otherwise, unless
    /// `force` says to forget the Account here anyway. Fails with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// when this Machine isn't signed in to `account`; one signed out elsewhere is only removed
    /// here. Answered with [`Response::Accounts`](crate::Response::Accounts).
    SignOutAccount {
        /// The Account.
        #[serde(with = "wire::id")]
        account: AccountId,
        /// Forget the Account on this Machine whatever the server answers:
        /// it can't be reached, such as one shut down for good, or it
        /// refuses. A server that wasn't told keeps listing this Machine
        /// until another Machine or its operator signs it out, and refuses
        /// its next sign-in until then. The notice says so.
        #[serde(default)]
        force: bool,
    },
    /// Signs another of `account`'s Machines out. Its token stops working
    /// at once and the server tells it so. This Machine's own id in the
    /// Account does what [`Request::SignOutAccount`] does. Fails with
    /// [`FailureKind::InvalidRequest`](crate::FailureKind::InvalidRequest)
    /// when this Machine isn't signed in to `account` and with
    /// [`FailureKind::SyncServer`](crate::FailureKind::SyncServer) when
    /// the server refuses, such as for a Machine not signed in to the
    /// Account. Answered with [`Response::Accounts`](crate::Response::Accounts).
    SignOutMachine {
        /// The Account.
        #[serde(with = "wire::id")]
        account: AccountId,
        /// The Machine.
        #[serde(with = "wire::id")]
        machine: MachineId,
    },
    /// Gives an Account an Alias, or takes it away: [`AccountAlias`](crate::AccountAlias).
    SetAccountAlias(crate::AccountAlias),
    /// About the keys of this Machine's Accounts: [`AccountKeyRequest`](crate::AccountKeyRequest).
    AccountKey(crate::AccountKeyRequest),
    /// About the pictures in Tasks' answers (ADR 0132): [`MediaRequest`](crate::MediaRequest).
    Media(crate::MediaRequest),
    /// The fingerprints of the Accounts in a shared Task (ADR 0098). Answered
    /// with [`Response::CollaboratorKeys`](crate::Response::CollaboratorKeys).
    CollaboratorKeys(crate::SharedTask),
    /// Asks whether each Grant can work on this machine. Answered with
    /// [`Response::Grants`](crate::Response::Grants).
    CheckGrants,
    /// What a new Task starts with when its request leaves it out. Answered
    /// with [`Response::NewTaskDefaults`](crate::Response::NewTaskDefaults).
    NewTaskDefaults,
    /// Changes what a new Task starts with when its request leaves it out
    /// (ADR 0040). Each Grant needs `access` to permit it, or the request
    /// fails with [`FailureKind::GrantNeedsHigherAccess`], and a level
    /// that needs a sandbox this machine can't run fails with
    /// [`FailureKind::SandboxUnavailable`](crate::FailureKind::SandboxUnavailable).
    /// Answered with
    /// [`Response::NewTaskDefaults`](crate::Response::NewTaskDefaults),
    /// holding what was stored.
    SetNewTaskDefaults {
        /// What new Tasks start with from now on.
        defaults: NewTaskDefaults,
    },
    /// Makes `account` the Default Account (ADR 0097) and leaves every
    /// other default as it is stored. Answered with
    /// [`Response::NewTaskDefaults`](crate::Response::NewTaskDefaults).
    SetDefaultAccount {
        /// The Default Account from now on.
        #[serde(with = "wire::account_choice")]
        account: AccountChoice,
    },
    /// Stars a model or takes its star off (ADR 0144). Answered with
    /// [`Response::NewTaskDefaults`](crate::Response::NewTaskDefaults).
    StarModel(crate::StarModel),
    /// What the daemon knows about itself, the user's `claude` and this
    /// machine, for the Settings screen and bug reports. Answered with
    /// [`Response::Diagnostics`](crate::Response::Diagnostics).
    Diagnostics,
    /// The hosts a sandbox may reach below Home access, read from
    /// `sandbox.json` now. Answered with
    /// [`Response::NetworkSettings`](crate::Response::NetworkSettings).
    NetworkSettings,
    /// Replaces the hosts the user added for Folder access, `network.allow`
    /// in `sandbox.json`, and the hosts of the MCP servers' exceptions it
    /// names, keeping everything else in the file (ADR 0048). Each host is
    /// a name, a `*.` wildcard or an IP address, or the request fails with
    /// [`FailureKind::InvalidRequest`] naming it; so does a server the file
    /// has no exception for, and a file that is read-only or can't be read.
    /// Applies from the next time a Task's `claude` starts. Answered with
    /// [`Response::NetworkSettings`](crate::Response::NetworkSettings),
    /// holding what the file now says.
    SetNetworkSettings {
        /// The hosts for Folder access, in the order Settings lists them.
        allow: Vec<String>,
        /// New hosts for MCP servers' exceptions. A server left out keeps
        /// its hosts.
        #[serde(default)]
        servers: Vec<ServerHosts>,
    },
    /// Every Connector this Machine knows, each with its default and what a
    /// Task in `scope` gets, and what `scope` itself says (ADR 0056). A
    /// Project, Automation or Task the daemon doesn't know fails with
    /// `UnknownProject`, `UnknownAutomation` or `UnknownTask`. Answered with [`Response::Connectors`](crate::Response::Connectors).
    Connectors {
        /// Whose say to read.
        scope: ConnectorScope,
    },
    /// Changes what a scope says about Connectors:
    /// [`ConnectorChanges`](crate::ConnectorChanges).
    SetConnectors(crate::ConnectorChanges),
    /// Makes `task` the Bridge Task (ADR 0124), or sets none: see
    /// [`EnsemblrBridge::task`](crate::EnsemblrBridge::task). Answered with `Done`.
    SetEnsemblrTask {
        /// The Task, or `None` for no Bridge Task.
        #[serde(default, with = "wire::optional_id")]
        task: Option<TaskId>,
    },
    /// Links Ensemblr Projects: see [`EnsemblrLinks`](crate::EnsemblrLinks).
    SetEnsemblrProjects(crate::EnsemblrLinks),
    /// Ensemblr's Projects: see [`Response::EnsemblrProjects`](crate::Response::EnsemblrProjects).
    ListEnsemblrProjects,
    /// Everything Concierge and its Tasks keep on disk, deleted Tasks
    /// included, measured now (ADR 0051). Answered with
    /// [`Response::Storage`](crate::Response::Storage).
    Storage,
    /// One Task's files on disk, as [`Request::Storage`] lists them, for
    /// the confirmation before it is deleted. Answered with
    /// [`Response::TaskStorage`](crate::Response::TaskStorage), or
    /// [`FailureKind::UnknownTask`](crate::FailureKind::UnknownTask) for a
    /// Task the history doesn't know.
    TaskStorage {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Moves files to the trash (ADR 0051). The daemon measures again and
    /// takes only paths its own [`Request::Storage`] answer lists as
    /// removable, inside a Scratch, a Task's Folders, a Project directory,
    /// the home directory, `~/.claude/projects` or the speech models'
    /// folder, reached without a symlink. Every other path stays, with the
    /// reason. Answered with [`Response::Trashed`](crate::Response::Trashed).
    TrashFiles {
        /// The paths, as the report lists them.
        paths: Vec<PathBuf>,
    },
    /// Asks the daemon to restart, so an upgraded binary replaces the one
    /// that runs. Answered with [`Response::Restarting`](crate::Response::Restarting) at once; the daemon
    /// then stops, ending every Task's `claude` as on any shutdown, and
    /// exits with a status that makes its service manager start it again.
    /// Without `now` it first waits until no Task is working or waiting for
    /// an answer; with `now` it stops at once, and a turn in progress ends
    /// as interrupted. Either way a Task resumes its Claude Code session on
    /// its next message. Asking again while a restart waits changes
    /// nothing, except that `now` stops the wait.
    RestartWhenIdle {
        /// Whether to stop even though Tasks are working.
        #[serde(default)]
        now: bool,
    },
    /// Withdraws a restart that is still waiting for Tasks to finish.
    /// Answered with [`Response::Done`](crate::Response::Done), whether or not one waited.
    CancelRestart,
    /// Whether a restart was asked for and hasn't happened yet, for a
    /// client that connects while one waits. Answered with
    /// [`Response::Restarting`](crate::Response::Restarting), whose
    /// `waiting` counts the Tasks working or waiting for an answer now
    /// (zero for a restart now), or with
    /// [`Response::Done`](crate::Response::Done) when none is pending.
    RestartStatus,
    /// Registers an overlay host for Computer use. Answered with
    /// [`Response::ComputerUseSubscribed`](crate::Response::ComputerUseSubscribed); see [`ComputerUseState`] for
    /// the updates that follow.
    SubscribeComputerUse,
    /// Answers an [`Update::ComputerUseConsent`] for the rest of the turn.
    AnswerComputerUseConsent {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The question.
        request: String,
        /// Whether the user allows it.
        allow: bool,
    },
    /// Says the overlay [`Update::ComputerUseOverlay`] asked for is shown.
    OverlayShown {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Stops a Task's Computer use session for the rest of its turn.
    StopComputerUse {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Ends a subscription.
    Unsubscribe {
        /// The id of the request that opened it.
        subscription: RequestId,
    },
}
