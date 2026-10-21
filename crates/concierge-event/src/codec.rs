//! How events and the records projected from them are written down.
//!
//! The log is replicated between Machines and outlives any one version of
//! Concierge, so its format is spelled out here instead of following the
//! domain types. A change to `concierge-core` changes these conversions,
//! never the JSON already on disk.

use std::fmt;
use std::path::{Path, PathBuf};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Folder, FolderMode, Grant, Harness, Model, Name, OutputChange, Project,
    ProjectId, SessionId, Task, TaskId, ThinkingLevel,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod automation;
mod connector;
mod files;
mod permission;
mod question;
mod skill;
mod task;

pub use automation::{StoredAutomation, StoredAutomationEvent, StoredRun, StoredRunOutcome};
pub use connector::StoredConnectorChoices;
pub use files::{
    StoredBlobRef, StoredFileContent, StoredFilesEvent, StoredProjectFile, StoredProjectFileRoot,
    StoredScratchFile,
};
pub use permission::{StoredAskReason, StoredPermissionOutcome};
pub use question::StoredAnsweredQuestion;
pub use skill::StoredSkillEvent;

use crate::event::{Event, NoticeRemedy, ProjectEvent};

/// Stored data that doesn't decode into the domain: bad JSON, or a value
/// the domain refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Corrupt(pub String);

impl fmt::Display for Corrupt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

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
    /// A group this version doesn't know, written by a newer Concierge on
    /// another Machine. It stays in the log and changes nothing here
    /// (ADR 0011). Each group has its own `Unknown` for a new kind.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredProjectEvent {
    Created {
        project: StoredProject,
    },
    Renamed {
        project: Uuid,
        name: String,
    },
    FolderAttached {
        project: Uuid,
        folder: PathBuf,
        /// Absent from a Folder attached read and write, and from every
        /// Folder attached before Folders could be read only.
        #[serde(default, skip_serializing_if = "StoredFolderMode::is_read_and_write")]
        mode: StoredFolderMode,
    },
    FolderDetached {
        project: Uuid,
        folder: PathBuf,
    },
    FolderModeChanged {
        project: Uuid,
        /// The Folder as attached.
        folder: PathBuf,
        mode: StoredFolderMode,
    },
    Placed {
        project: Uuid,
        rank: i64,
    },
    Deleted {
        project: Uuid,
    },
    ConnectorsChanged {
        project: Uuid,
        #[serde(default)]
        choices: StoredConnectorChoices,
    },
    FolderMapped {
        project: Uuid,
        /// The Folder as attached.
        folder: PathBuf,
        /// Where it is on the Machine that wrote the event, `null` to
        /// forget the mapping.
        #[serde(default)]
        path: Option<PathBuf>,
    },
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
    },
    CollaboratorRemoved {
        task: Uuid,
        account: Uuid,
        email: String,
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
pub struct StoredProject {
    pub id: Uuid,
    pub name: String,
    pub folders: Vec<PathBuf>,
    /// Those of `folders` that are read only (ADR 0092). A list beside
    /// `folders` rather than a mode in it, so a Concierge from before reads
    /// the Folders as it always did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_only: Vec<PathBuf>,
}

/// Whether a Folder is read only, as the log keeps it (ADR 0092).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredFolderMode {
    #[default]
    ReadAndWrite,
    ReadOnly,
    /// A mode a newer Concierge wrote. It reads as read only, the mode
    /// that allows least, so a Folder is never writable that the user
    /// meant to protect.
    #[serde(other)]
    Unknown,
}

impl StoredFolderMode {
    pub const fn from_mode(mode: FolderMode) -> Self {
        match mode {
            FolderMode::ReadAndWrite => Self::ReadAndWrite,
            FolderMode::ReadOnly => Self::ReadOnly,
        }
    }

    pub const fn to_mode(self) -> FolderMode {
        match self {
            Self::ReadAndWrite => FolderMode::ReadAndWrite,
            Self::ReadOnly | Self::Unknown => FolderMode::ReadOnly,
        }
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes a reference"
    )]
    const fn is_read_and_write(&self) -> bool {
        matches!(self, Self::ReadAndWrite)
    }
}

/// `marks` with `folder` marked read only for `mode`, or unmarked for read
/// and write, each Folder once: how a stored record follows a Folder's
/// mode.
pub fn mark(marks: &[PathBuf], folder: &Path, mode: StoredFolderMode) -> Vec<PathBuf> {
    let unmarked = detach(marks, folder);
    if mode.to_mode().is_read_only() {
        attach(&unmarked, folder.to_owned())
    } else {
        unmarked
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredTask {
    pub id: Uuid,
    pub claude_session: Uuid,
    pub project: Option<Uuid>,
    pub folders: Vec<PathBuf>,
    /// The Folders the Task made read only for itself, its own and its
    /// Project's (ADR 0092).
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

/// `value` as JSON.
pub fn to_json<T: Serialize>(value: &T) -> Result<String, Corrupt> {
    serde_json::to_string(value).map_err(corrupt)
}

/// `json` read back.
pub fn from_json<T: for<'de> Deserialize<'de>>(json: &str) -> Result<T, Corrupt> {
    serde_json::from_str(json).map_err(corrupt)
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
            Self::Unknown => None,
        })
    }
}

impl StoredProjectEvent {
    fn from_event(event: &ProjectEvent) -> Self {
        match event {
            ProjectEvent::Created(project) => Self::Created {
                project: StoredProject::from_project(project),
            },
            ProjectEvent::Renamed { project, name } => Self::Renamed {
                project: project.uuid(),
                name: name.as_str().to_owned(),
            },
            ProjectEvent::FolderAttached {
                project,
                folder,
                mode,
            } => Self::FolderAttached {
                project: project.uuid(),
                folder: folder.path().to_owned(),
                mode: StoredFolderMode::from_mode(*mode),
            },
            ProjectEvent::FolderModeChanged {
                project,
                folder,
                mode,
            } => Self::FolderModeChanged {
                project: project.uuid(),
                folder: folder.path().to_owned(),
                mode: StoredFolderMode::from_mode(*mode),
            },
            ProjectEvent::FolderDetached { project, folder } => Self::FolderDetached {
                project: project.uuid(),
                folder: folder.path().to_owned(),
            },
            ProjectEvent::Placed { project, rank } => Self::Placed {
                project: project.uuid(),
                rank: *rank,
            },
            ProjectEvent::Deleted { project } => Self::Deleted {
                project: project.uuid(),
            },
            ProjectEvent::ConnectorsChanged { project, choices } => Self::ConnectorsChanged {
                project: project.uuid(),
                choices: StoredConnectorChoices::from_choices(choices),
            },
            ProjectEvent::FolderMapped {
                project,
                folder,
                path,
            } => Self::FolderMapped {
                project: project.uuid(),
                folder: folder.path().to_owned(),
                path: path.as_ref().map(|path| path.path().to_owned()),
            },
        }
    }

    fn to_event(&self) -> Result<Option<ProjectEvent>, Corrupt> {
        let project = |id: &Uuid| ProjectId::from_uuid(*id);
        match self {
            Self::Created { project } => project.to_project().map(ProjectEvent::Created),
            Self::Renamed { project: id, name } => {
                to_name(name).map(|name| ProjectEvent::Renamed {
                    project: project(id),
                    name,
                })
            }
            Self::FolderAttached {
                project: id,
                folder,
                mode,
            } => to_folder(folder).map(|folder| ProjectEvent::FolderAttached {
                project: project(id),
                folder,
                mode: mode.to_mode(),
            }),
            Self::FolderModeChanged {
                project: id,
                folder,
                mode,
            } => to_folder(folder).map(|folder| ProjectEvent::FolderModeChanged {
                project: project(id),
                folder,
                mode: mode.to_mode(),
            }),
            Self::FolderDetached {
                project: id,
                folder,
            } => to_folder(folder).map(|folder| ProjectEvent::FolderDetached {
                project: project(id),
                folder,
            }),
            Self::Placed { project: id, rank } => Ok(ProjectEvent::Placed {
                project: project(id),
                rank: *rank,
            }),
            Self::Deleted { project: id } => Ok(ProjectEvent::Deleted {
                project: project(id),
            }),
            Self::ConnectorsChanged {
                project: id,
                choices,
            } => Ok(ProjectEvent::ConnectorsChanged {
                project: project(id),
                choices: choices.to_choices(),
            }),
            Self::FolderMapped {
                project: id,
                folder,
                path,
            } => Ok(ProjectEvent::FolderMapped {
                project: project(id),
                folder: to_folder(folder)?,
                path: to_mapped_path(path.as_deref())?,
            }),
            Self::Unknown => return Ok(None),
        }
        .map(Some)
    }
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

/// `paths` with `path` added at the end, unless it is already there.
pub fn attach(paths: &[PathBuf], path: PathBuf) -> Vec<PathBuf> {
    if paths.contains(&path) {
        paths.to_vec()
    } else {
        paths.iter().cloned().chain([path]).collect()
    }
}

/// `paths` without `path`.
pub fn detach(paths: &[PathBuf], path: &Path) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|kept| kept.as_path() != path)
        .cloned()
        .collect()
}

impl StoredProject {
    fn from_project(project: &Project) -> Self {
        Self {
            id: project.id().uuid(),
            name: project.name().as_str().to_owned(),
            folders: folder_paths(project.folders()),
            read_only: folder_paths(project.read_only_folders()),
        }
    }

    pub fn to_project(&self) -> Result<Project, Corrupt> {
        let project = Project::new(ProjectId::from_uuid(self.id), to_name(&self.name)?);
        let project = to_folders(&self.folders)?
            .into_iter()
            .fold(project, Project::with_folder);
        Ok(to_folders(&self.read_only)?
            .into_iter()
            .fold(project, |project, folder| {
                project.with_folder_mode(folder, FolderMode::ReadOnly)
            }))
    }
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
        .with_harness(to_harness(self.harness.as_deref())?);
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
