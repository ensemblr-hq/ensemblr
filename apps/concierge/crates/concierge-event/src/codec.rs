//! How events and the records projected from them are written down.
//!
//! The log is replicated between Machines and outlives any one version of
//! Concierge, so its format is spelled out here instead of following the
//! domain types. A change to `concierge-core` changes these conversions,
//! never the JSON already on disk.

use std::fmt;
use std::path::{Path, PathBuf};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Folder, FolderMode, Grant, Harness, Model, Name,
    OutputChange, ProjectId, SessionId, Task, TaskId, ThinkingLevel,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod automation;
mod connector;
mod ensemblr;
mod files;
mod folder;
mod permission;
mod project;
mod question;
mod skill;
mod task;

pub use automation::{StoredAutomation, StoredAutomationEvent, StoredRun, StoredRunOutcome};
pub use connector::StoredConnectorChoices;
pub use ensemblr::StoredEnsemblrProject;
pub use files::{
    StoredBlobRef, StoredFileContent, StoredFilesEvent, StoredProjectFile, StoredProjectFileRoot,
    StoredScratchFile,
};
pub use folder::{StoredFolderMode, attach, detach, mark};
pub use permission::{StoredAskReason, StoredPermissionOutcome};
pub use project::{StoredProject, StoredProjectEvent};
pub use question::StoredAnsweredQuestion;
pub use skill::StoredSkillEvent;

use crate::event::{Event, NoticeRemedy};
use crate::subject;

pub use ensemblr_event::{Corrupt, from_json, to_json};

fn corrupt(what: impl fmt::Display) -> Corrupt {
    Corrupt(what.to_string())
}

/// An event as JSON in the log: `group` says what it is about and `kind`
/// what happened, so `{"group":"task","kind":"renamed",...}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "group", rename_all = "snake_case")]
pub enum StoredEvent {
    Project(StoredProjectEvent),
    Task(StoredTaskEvent),
    Activity(StoredActivity),
    Automation(StoredAutomationEvent),
    Skill(StoredSkillEvent),
    Files(StoredFilesEvent),
    /// What is left of an event removed for good (ADR 0079, 0095, 0097):
    /// the Task it was in, if any, and nothing it said. It changes nothing,
    /// and [`decode_event`] reads it as `None`.
    Tombstone {
        /// Absent from the tombstone of an event that is in no Task.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<Uuid>,
    },
    /// A group this version doesn't know, written by a newer Concierge on
    /// another Machine. It stays in the log and changes nothing here
    /// (ADR 0011). Each group has its own `Unknown` for a new kind.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredTaskEvent {
    Created {
        task: StoredTask,
    },
    Renamed {
        task: Uuid,
        title: String,
    },
    Pinned {
        task: Uuid,
        rank: i64,
    },
    Unpinned {
        task: Uuid,
    },
    Placed {
        task: Uuid,
        place: i64,
    },
    Moved {
        task: Uuid,
        /// `null` for a Task that left its Project.
        project: Option<Uuid>,
    },
    FolderAttached {
        task: Uuid,
        folder: PathBuf,
        /// As in the Project's.
        #[serde(default, skip_serializing_if = "StoredFolderMode::is_read_and_write")]
        mode: StoredFolderMode,
    },
    FolderDetached {
        task: Uuid,
        folder: PathBuf,
    },
    FolderModeChanged {
        task: Uuid,
        /// The Folder as attached, the Task's own or its Project's.
        folder: PathBuf,
        mode: StoredFolderMode,
    },
    FolderMapped {
        task: Uuid,
        /// The Folder as attached.
        folder: PathBuf,
        /// Where it is on the Machine that wrote the event, `null` to
        /// forget the mapping.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    AccessChanged {
        task: Uuid,
        access: StoredAccess,
    },
    ApprovalModeChanged {
        task: Uuid,
        approval_mode: StoredApprovalMode,
    },
    ModelChanged {
        task: Uuid,
        /// Absent or `null` for Claude Code's default.
        #[serde(default)]
        model: Option<String>,
    },
    ThinkingLevelChanged {
        task: Uuid,
        /// Claude Code's word for it, absent or `null` for Claude Code's
        /// default.
        #[serde(default)]
        level: Option<String>,
    },
    HarnessChanged {
        task: Uuid,
        /// The Harness's word, as the Task's own record has it.
        harness: String,
        /// Absent for the Harness's default model.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The thinking level's word, absent for the Harness's default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        level: Option<String>,
    },
    AccountPicked {
        task: Uuid,
        /// The Account, `null` for This Machine only.
        account: Option<Uuid>,
    },
    SessionStarted {
        task: Uuid,
        /// The Harness's session, in the field the Task's own record calls
        /// `claude_session`.
        session: Uuid,
    },
    ConnectorsChanged {
        task: Uuid,
        #[serde(default)]
        choices: StoredConnectorChoices,
    },
    EnsemblrProjectsSet {
        task: Uuid,
        #[serde(default)]
        projects: Vec<StoredEnsemblrProject>,
    },
    Archived {
        task: Uuid,
    },
    Unarchived {
        task: Uuid,
    },
    Deleted {
        task: Uuid,
    },
    CollaboratorInvited {
        task: Uuid,
        account: Uuid,
        email: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        public_key: Option<String>,
    },
    CollaboratorRemoved {
        task: Uuid,
        account: Uuid,
        email: String,
        /// Absent from a removal written before it named the epoch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        epoch: Option<u32>,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredActivity {
    Message {
        task: Uuid,
        author: StoredAuthor,
        text: String,
        /// Absent from messages without attachments, and from every
        /// message written before Attachments existed.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attachments: Vec<PathBuf>,
        /// Absent from messages that mention no file with "@", and from
        /// every message written before mentions were recorded.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mentions: Vec<PathBuf>,
        /// The call that started the Subagent that wrote it. Absent from
        /// the user's and Claude's own messages, and from every message
        /// written before Subagents were recorded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subagent: Option<String>,
    },
    ToolCalled {
        task: Uuid,
        call: String,
        tool: String,
        input: String,
        /// As in `Message`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subagent: Option<String>,
    },
    ToolFinished {
        task: Uuid,
        call: String,
        output: String,
        failed: bool,
        /// Absent before refusals were told apart from failures.
        #[serde(default)]
        refused: bool,
        /// As in `Message`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subagent: Option<String>,
    },
    OutputRecorded {
        task: Uuid,
        path: PathBuf,
        change: StoredOutputChange,
    },
    Notice {
        task: Uuid,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        remedy: Option<StoredNoticeRemedy>,
    },
    CommandOutput {
        task: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        text: String,
    },
    QuestionsAnswered {
        task: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call: Option<String>,
        questions: Vec<StoredAnsweredQuestion>,
        declined: bool,
    },
    PermissionAsked {
        task: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call: Option<String>,
        tool: String,
        reason: StoredAskReason,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trigger: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deleter: Option<String>,
        outcome: StoredPermissionOutcome,
        /// As in `Message`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subagent: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredTask {
    pub id: Uuid,
    pub claude_session: Uuid,
    pub project: Option<Uuid>,
    pub folders: Vec<PathBuf>,
    /// The Folders the Task made read only for itself, its own and its
    /// Project's (ADR 0093).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_only: Vec<PathBuf>,
    pub access: StoredAccess,
    pub approval_mode: StoredApprovalMode,
    /// Absent from a Task on Claude Code's default, and from every Task
    /// recorded before models could be picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Claude Code's word for its thinking level. Absent from a Task at
    /// Claude Code's default, and from every Task recorded before levels
    /// could be set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_level: Option<String>,
    /// The Harness's word, `codex` or `pi`. Absent from a Task on Claude Code, and
    /// from every Task recorded before Tasks could run on another Harness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    /// The Ensemblr Projects it linked itself. Absent from a Task with
    /// none, and from every Task recorded before Tasks could link them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ensemblr_projects: Vec<StoredEnsemblrProject>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAccess {
    level: StoredAccessLevel,
    browser_control: bool,
    computer_use: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredAccessLevel {
    Sandboxed,
    FolderAccess,
    HomeAccess,
    FullAccess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredApprovalMode {
    Ask,
    Auto,
    NeverAsk,
    /// A mode a newer Concierge wrote. It reads as Ask, the mode that asks
    /// most, so a Task never asks less than the user chose (ADR 0084).
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredAuthor {
    User,
    Claude,
}

/// Where a notice sends the user, as the log keeps it. A remedy a newer
/// Concierge wrote reads as [`StoredNoticeRemedy::Unknown`], so the notice
/// keeps its text and goes without one (ADR 0011).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "to", rename_all = "snake_case")]
pub enum StoredNoticeRemedy {
    NetworkSettings {
        #[serde(default)]
        refused: Vec<String>,
    },
    Connectors {
        #[serde(default)]
        connectors: Vec<String>,
    },
    Continue,
    #[serde(other)]
    Unknown,
}

impl StoredNoticeRemedy {
    fn from_remedy(remedy: &NoticeRemedy) -> Self {
        match remedy {
            NoticeRemedy::NetworkSettings { refused } => Self::NetworkSettings {
                refused: refused.clone(),
            },
            NoticeRemedy::Connectors { connectors } => Self::Connectors {
                connectors: connectors.clone(),
            },
            NoticeRemedy::Continue => Self::Continue,
        }
    }

    /// The remedy, or `None` for one this version doesn't know.
    fn to_remedy(&self) -> Option<NoticeRemedy> {
        Some(match self {
            Self::NetworkSettings { refused } => NoticeRemedy::NetworkSettings {
                refused: refused.clone(),
            },
            Self::Connectors { connectors } => NoticeRemedy::Connectors {
                connectors: connectors.clone(),
            },
            Self::Continue => NoticeRemedy::Continue,
            Self::Unknown => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredOutputChange {
    Created,
    Changed,
}
/// Concierge's events as `ensemblr-event` reads and writes them: through
/// [`encode_event`] and [`decode_event`], about the Task [`subject::of`]
/// names.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConciergeCodec;

impl ensemblr_event::Codec for ConciergeCodec {
    type Event = Event;

    fn encode(event: &Event) -> Result<String, Corrupt> {
        encode_event(event)
    }

    fn decode(json: &str) -> Result<Option<Event>, Corrupt> {
        decode_event(json)
    }

    fn subject(event: &Event) -> Option<ensemblr_event::Subject> {
        subject::of(event)
    }
}

/// `event` as the JSON that goes in the log.
///
/// # Errors
///
/// [`Corrupt`] when the event can't be written down, which a well-formed
/// event never hits.
pub fn encode_event(event: &Event) -> Result<String, Corrupt> {
    to_json(&StoredEvent::from_event(event))
}

/// The event the log's `json` holds, or `None` when it is of a group or
/// kind this version doesn't know, written by a newer Concierge on another
/// Machine. Such an event stays in the log and changes nothing here
/// (ADR 0011).
///
/// # Errors
///
/// [`Corrupt`] when `json` is not an event, or holds a value the domain
/// refuses.
pub fn decode_event(json: &str) -> Result<Option<Event>, Corrupt> {
    from_json::<StoredEvent>(json)?.to_event()
}

impl StoredEvent {
    pub fn from_event(event: &Event) -> Self {
        match event {
            Event::Project(event) => Self::Project(StoredProjectEvent::from_event(event)),
            Event::Task(event) => Self::Task(StoredTaskEvent::from_event(event)),
            Event::Activity(activity) => Self::Activity(StoredActivity::from_activity(activity)),
            Event::Automation(event) => Self::Automation(StoredAutomationEvent::from_event(event)),
            Event::Skill(event) => Self::Skill(StoredSkillEvent::from_event(event)),
            Event::Files(event) => Self::Files(StoredFilesEvent::from_event(event)),
        }
    }

    /// The event this stands for, or `None` for a group or kind this version
    /// doesn't know.
    pub fn to_event(&self) -> Result<Option<Event>, Corrupt> {
        Ok(match self {
            Self::Project(event) => event.to_event()?.map(Event::Project),
            Self::Task(event) => event.to_event()?.map(Event::Task),
            Self::Activity(activity) => activity.to_activity()?.map(Event::Activity),
            Self::Automation(event) => event.to_event()?.map(Event::Automation),
            Self::Skill(event) => event.to_event()?.map(Event::Skill),
            Self::Files(event) => event.to_event()?.map(Event::Files),
            Self::Tombstone { .. } | Self::Unknown => None,
        })
    }
}

/// The payload that replaces each event of `task` once the Task is removed
/// from the Sync server for good (ADR 0079, 0095):
/// `{"group":"tombstone","task":"<id>"}`, byte for byte, so the server, the
/// store and the store's trigger all write and recognise the same text.
#[must_use]
pub fn tombstone(task: TaskId) -> String {
    format!(r#"{{"group":"tombstone","task":"{task}"}}"#)
}

/// The payload that replaces an event in no Task once it is removed for
/// good, as a Project's events are when the Project moves to another
/// Account (ADR 0097), byte for byte.
pub const BARE_TOMBSTONE: &str = r#"{"group":"tombstone"}"#;

/// The tombstone of an event in `task`, or [`BARE_TOMBSTONE`] for an event
/// in no Task.
#[must_use]
pub fn tombstone_of(task: Option<TaskId>) -> String {
    task.map_or_else(|| BARE_TOMBSTONE.to_owned(), tombstone)
}

/// The Task `payload` is the tombstone of, if it is a Task's tombstone.
/// [`BARE_TOMBSTONE`] names no Task, so it reads as `None` here; see
/// [`is_tombstone`].
#[must_use]
pub fn tombstoned(payload: &str) -> Option<TaskId> {
    match from_json::<StoredEvent>(payload) {
        Ok(StoredEvent::Tombstone { task }) => task.map(TaskId::from_uuid),
        _ => None,
    }
}

/// Whether `payload` is a tombstone, a Task's or [`BARE_TOMBSTONE`].
#[must_use]
pub fn is_tombstone(payload: &str) -> bool {
    matches!(
        from_json::<StoredEvent>(payload),
        Ok(StoredEvent::Tombstone { .. })
    )
}

fn to_name(name: &str) -> Result<Name, Corrupt> {
    Name::new(name).map_err(corrupt)
}

fn to_model(model: Option<&str>) -> Result<Option<Model>, Corrupt> {
    model.map(Model::new).transpose().map_err(corrupt)
}

fn to_thinking_level(word: Option<&str>) -> Result<Option<ThinkingLevel>, Corrupt> {
    word.map(|word| {
        ThinkingLevel::from_word(word)
            .ok_or_else(|| Corrupt(format!("{word:?} isn't a thinking level")))
    })
    .transpose()
}

fn to_harness(word: Option<&str>) -> Result<Harness, Corrupt> {
    word.map_or(Ok(Harness::ClaudeCode), |word| {
        Harness::from_word(word).ok_or_else(|| Corrupt(format!("{word:?} isn't a harness")))
    })
}

fn to_folder(path: &Path) -> Result<Folder, Corrupt> {
    Folder::new(path).map_err(corrupt)
}

fn to_mapped_path(path: Option<&Path>) -> Result<Option<Folder>, Corrupt> {
    path.map(to_folder).transpose()
}

fn to_folders(paths: &[PathBuf]) -> Result<Vec<Folder>, Corrupt> {
    paths.iter().map(PathBuf::as_path).map(to_folder).collect()
}

fn folder_paths<'a>(folders: impl IntoIterator<Item = &'a Folder>) -> Vec<PathBuf> {
    folders
        .into_iter()
        .map(|folder| folder.path().to_owned())
        .collect()
}

impl StoredTask {
    pub fn from_task(task: &Task) -> Self {
        Self {
            id: task.id().uuid(),
            claude_session: task.session().uuid(),
            project: task.project().map(ProjectId::uuid),
            folders: folder_paths(task.own_folders()),
            read_only: folder_paths(task.read_only_marks()),
            access: StoredAccess::from_access(task.access()),
            approval_mode: StoredApprovalMode::from_mode(task.approval_mode()),
            model: task.model().map(|model| model.as_str().to_owned()),
            thinking_level: task.thinking_level().map(|level| level.word().to_owned()),
            harness: Some(task.harness())
                .filter(|harness| *harness != Harness::ClaudeCode)
                .map(|harness| harness.word().to_owned()),
            ensemblr_projects: StoredEnsemblrProject::from_list(task.own_ensemblr_projects()),
        }
    }

    pub fn to_task(&self) -> Result<Task, Corrupt> {
        let task = Task::new(
            TaskId::from_uuid(self.id),
            SessionId::from_uuid(self.claude_session),
            self.access.to_access()?,
            self.approval_mode.to_mode(),
        );
        let task = match self.project {
            Some(project) => task.in_project(ProjectId::from_uuid(project)),
            None => task,
        }
        .with_model(to_model(self.model.as_deref())?)
        .with_thinking_level(to_thinking_level(self.thinking_level.as_deref())?)
        .with_harness(to_harness(self.harness.as_deref())?)
        .with_ensemblr_projects(StoredEnsemblrProject::to_list(&self.ensemblr_projects)?);
        let task = to_folders(&self.folders)?
            .into_iter()
            .fold(task, Task::with_folder);
        Ok(to_folders(&self.read_only)?
            .into_iter()
            .fold(task, |task, folder| {
                task.with_folder_mode(folder, FolderMode::ReadOnly)
            }))
    }
}

impl StoredAccess {
    fn from_access(access: Access) -> Self {
        Self {
            level: match access.level() {
                AccessLevel::Sandboxed => StoredAccessLevel::Sandboxed,
                AccessLevel::FolderAccess => StoredAccessLevel::FolderAccess,
                AccessLevel::HomeAccess => StoredAccessLevel::HomeAccess,
                AccessLevel::FullAccess => StoredAccessLevel::FullAccess,
            },
            browser_control: access.grants().contains(Grant::BrowserControl),
            computer_use: access.grants().contains(Grant::ComputerUse),
        }
    }

    fn to_access(self) -> Result<Access, Corrupt> {
        let level = match self.level {
            StoredAccessLevel::Sandboxed => AccessLevel::Sandboxed,
            StoredAccessLevel::FolderAccess => AccessLevel::FolderAccess,
            StoredAccessLevel::HomeAccess => AccessLevel::HomeAccess,
            StoredAccessLevel::FullAccess => AccessLevel::FullAccess,
        };
        [
            (Grant::BrowserControl, self.browser_control),
            (Grant::ComputerUse, self.computer_use),
        ]
        .into_iter()
        .filter(|(_, on)| *on)
        .try_fold(Access::new(level), |access, (grant, _)| {
            access.with_grant(grant).map_err(corrupt)
        })
    }
}

impl StoredApprovalMode {
    fn from_mode(mode: ApprovalMode) -> Self {
        match mode {
            ApprovalMode::Ask => Self::Ask,
            ApprovalMode::Auto => Self::Auto,
            ApprovalMode::NeverAsk => Self::NeverAsk,
        }
    }

    fn to_mode(self) -> ApprovalMode {
        match self {
            Self::Ask | Self::Unknown => ApprovalMode::Ask,
            Self::Auto => ApprovalMode::Auto,
            Self::NeverAsk => ApprovalMode::NeverAsk,
        }
    }
}

impl StoredOutputChange {
    fn from_change(change: OutputChange) -> Self {
        match change {
            OutputChange::Created => Self::Created,
            OutputChange::Changed => Self::Changed,
        }
    }

    pub fn to_change(self) -> OutputChange {
        match self {
            Self::Created => OutputChange::Created,
            Self::Changed => OutputChange::Changed,
        }
    }

    /// How the outputs table spells it.
    pub fn spelled(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Changed => "changed",
        }
    }

    pub fn from_spelled(spelled: &str) -> Result<Self, Corrupt> {
        match spelled {
            "created" => Ok(Self::Created),
            "changed" => Ok(Self::Changed),
            other => Err(corrupt(format!("unknown Output change {other:?}"))),
        }
    }

    /// What the file is to its Task after a further `later` change. A file
    /// the Task created stays created however often it changes afterwards.
    pub fn then(self, later: Self) -> Self {
        match self {
            Self::Created => Self::Created,
            Self::Changed => later,
        }
    }
}

#[cfg(test)]
mod tests;
