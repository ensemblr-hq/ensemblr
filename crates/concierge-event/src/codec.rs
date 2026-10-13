//! How events and the records projected from them are written down.
//!
//! The log is replicated between Machines and outlives any one version of
//! Concierge, so its format is spelled out here instead of following the
//! domain types. A change to `concierge-core` changes these conversions,
//! never the JSON already on disk.

use std::fmt;
use std::path::{Path, PathBuf};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, ClaudeSessionId, Folder, Grant, Model, Name, Output,
    OutputChange, Project, ProjectId, Task, TaskId, ThinkingLevel,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod automation;
mod connector;
mod question;

pub use automation::{StoredAutomation, StoredAutomationEvent, StoredRun, StoredRunOutcome};
pub use connector::StoredConnectorChoices;
pub use question::StoredAnsweredQuestion;

use crate::event::{Author, Event, NoticeRemedy, ProjectEvent, TaskActivity, TaskEvent};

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
    },
    FolderDetached {
        project: Uuid,
        folder: PathBuf,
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
    },
    FolderDetached {
        task: Uuid,
        folder: PathBuf,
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
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredProject {
    pub id: Uuid,
    pub name: String,
    pub folders: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredTask {
    pub id: Uuid,
    pub claude_session: Uuid,
    pub project: Option<Uuid>,
    pub folders: Vec<PathBuf>,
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
            ProjectEvent::FolderAttached { project, folder } => Self::FolderAttached {
                project: project.uuid(),
                folder: folder.path().to_owned(),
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
            } => to_folder(folder).map(|folder| ProjectEvent::FolderAttached {
                project: project(id),
                folder,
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
            Self::Unknown => return Ok(None),
        }
        .map(Some)
    }
}

impl StoredTaskEvent {
    fn from_event(event: &TaskEvent) -> Self {
        let id = event.task().uuid();
        match event {
            TaskEvent::Created(task) => Self::Created {
                task: StoredTask::from_task(task),
            },
            TaskEvent::Renamed { title, .. } => Self::Renamed {
                task: id,
                title: title.as_str().to_owned(),
            },
            TaskEvent::Pinned { rank, .. } => Self::Pinned {
                task: id,
                rank: *rank,
            },
            TaskEvent::Unpinned { .. } => Self::Unpinned { task: id },
            TaskEvent::Placed { place, .. } => Self::Placed {
                task: id,
                place: *place,
            },
            TaskEvent::Moved { project, .. } => Self::Moved {
                task: id,
                project: project.map(ProjectId::uuid),
            },
            TaskEvent::FolderAttached { folder, .. } => Self::FolderAttached {
                task: id,
                folder: folder.path().to_owned(),
            },
            TaskEvent::FolderDetached { folder, .. } => Self::FolderDetached {
                task: id,
                folder: folder.path().to_owned(),
            },
            TaskEvent::AccessChanged { access, .. } => Self::AccessChanged {
                task: id,
                access: StoredAccess::from_access(*access),
            },
            TaskEvent::ApprovalModeChanged { approval_mode, .. } => Self::ApprovalModeChanged {
                task: id,
                approval_mode: StoredApprovalMode::from_mode(*approval_mode),
            },
            TaskEvent::ModelChanged { model, .. } => Self::ModelChanged {
                task: id,
                model: model.as_ref().map(|model| model.as_str().to_owned()),
            },
            TaskEvent::ThinkingLevelChanged { level, .. } => Self::ThinkingLevelChanged {
                task: id,
                level: level.map(|level| level.word().to_owned()),
            },
            TaskEvent::ConnectorsChanged { choices, .. } => Self::ConnectorsChanged {
                task: id,
                choices: StoredConnectorChoices::from_choices(choices),
            },
            TaskEvent::Archived { .. } => Self::Archived { task: id },
            TaskEvent::Unarchived { .. } => Self::Unarchived { task: id },
            TaskEvent::Deleted { .. } => Self::Deleted { task: id },
        }
    }

    fn to_event(&self) -> Result<Option<TaskEvent>, Corrupt> {
        let task = |id: &Uuid| TaskId::from_uuid(*id);
        match self {
            Self::Created { task } => task.to_task().map(TaskEvent::Created),
            Self::Renamed { task: id, title } => to_name(title).map(|title| TaskEvent::Renamed {
                task: task(id),
                title,
            }),
            Self::Pinned { task: id, rank } => Ok(TaskEvent::Pinned {
                task: task(id),
                rank: *rank,
            }),
            Self::Unpinned { task: id } => Ok(TaskEvent::Unpinned { task: task(id) }),
            Self::Placed { task: id, place } => Ok(TaskEvent::Placed {
                task: task(id),
                place: *place,
            }),
            Self::Moved { task: id, project } => Ok(TaskEvent::Moved {
                task: task(id),
                project: project.map(ProjectId::from_uuid),
            }),
            Self::FolderAttached { task: id, folder } => {
                to_folder(folder).map(|folder| TaskEvent::FolderAttached {
                    task: task(id),
                    folder,
                })
            }
            Self::FolderDetached { task: id, folder } => {
                to_folder(folder).map(|folder| TaskEvent::FolderDetached {
                    task: task(id),
                    folder,
                })
            }
            Self::AccessChanged { task: id, access } => {
                access.to_access().map(|access| TaskEvent::AccessChanged {
                    task: task(id),
                    access,
                })
            }
            Self::ApprovalModeChanged {
                task: id,
                approval_mode,
            } => Ok(TaskEvent::ApprovalModeChanged {
                task: task(id),
                approval_mode: approval_mode.to_mode(),
            }),
            Self::ModelChanged { task: id, model } => {
                to_model(model.as_deref()).map(|model| TaskEvent::ModelChanged {
                    task: task(id),
                    model,
                })
            }
            Self::ThinkingLevelChanged { task: id, level } => to_thinking_level(level.as_deref())
                .map(|level| TaskEvent::ThinkingLevelChanged {
                    task: task(id),
                    level,
                }),
            Self::ConnectorsChanged { task: id, choices } => Ok(TaskEvent::ConnectorsChanged {
                task: task(id),
                choices: choices.to_choices(),
            }),
            Self::Archived { task: id } => Ok(TaskEvent::Archived { task: task(id) }),
            Self::Unarchived { task: id } => Ok(TaskEvent::Unarchived { task: task(id) }),
            Self::Deleted { task: id } => Ok(TaskEvent::Deleted { task: task(id) }),
            Self::Unknown => return Ok(None),
        }
        .map(Some)
    }
}

impl StoredActivity {
    fn from_activity(activity: &TaskActivity) -> Self {
        let task = activity.task().uuid();
        match activity {
            TaskActivity::Message {
                author,
                text,
                attachments,
                mentions,
                subagent,
                ..
            } => Self::Message {
                task,
                author: StoredAuthor::from_author(*author),
                text: text.clone(),
                attachments: attachments.clone(),
                mentions: mentions.clone(),
                subagent: subagent.clone(),
            },
            TaskActivity::ToolCalled {
                call,
                tool,
                input,
                subagent,
                ..
            } => Self::ToolCalled {
                task,
                call: call.clone(),
                tool: tool.clone(),
                input: input.clone(),
                subagent: subagent.clone(),
            },
            TaskActivity::ToolFinished {
                call,
                output,
                failed,
                refused,
                subagent,
                ..
            } => Self::ToolFinished {
                task,
                call: call.clone(),
                output: output.clone(),
                failed: *failed,
                refused: *refused,
                subagent: subagent.clone(),
            },
            TaskActivity::OutputRecorded { output, .. } => Self::OutputRecorded {
                task,
                path: output.path().to_owned(),
                change: StoredOutputChange::from_change(output.change()),
            },
            TaskActivity::Notice { text, remedy, .. } => Self::Notice {
                task,
                text: text.clone(),
                remedy: remedy.as_ref().map(StoredNoticeRemedy::from_remedy),
            },
            TaskActivity::CommandOutput { command, text, .. } => Self::CommandOutput {
                task,
                command: command.clone(),
                text: text.clone(),
            },
            TaskActivity::QuestionsAnswered {
                call,
                questions,
                declined,
                ..
            } => Self::QuestionsAnswered {
                task,
                call: call.clone(),
                questions: questions
                    .iter()
                    .map(StoredAnsweredQuestion::from_question)
                    .collect(),
                declined: *declined,
            },
        }
    }

    fn to_activity(&self) -> Result<Option<TaskActivity>, Corrupt> {
        let task = |id: &Uuid| TaskId::from_uuid(*id);
        Ok(Some(match self {
            Self::Message {
                task: id,
                author,
                text,
                attachments,
                mentions,
                subagent,
            } => TaskActivity::Message {
                task: task(id),
                author: author.to_author(),
                text: text.clone(),
                attachments: attachments.clone(),
                mentions: mentions.clone(),
                subagent: subagent.clone(),
            },
            Self::ToolCalled {
                task: id,
                call,
                tool,
                input,
                subagent,
            } => TaskActivity::ToolCalled {
                task: task(id),
                call: call.clone(),
                tool: tool.clone(),
                input: input.clone(),
                subagent: subagent.clone(),
            },
            Self::ToolFinished {
                task: id,
                call,
                output,
                failed,
                refused,
                subagent,
            } => TaskActivity::ToolFinished {
                task: task(id),
                call: call.clone(),
                output: output.clone(),
                failed: *failed,
                refused: *refused,
                subagent: subagent.clone(),
            },
            Self::OutputRecorded {
                task: id,
                path,
                change,
            } => TaskActivity::OutputRecorded {
                task: task(id),
                output: Output::new(path.clone(), change.to_change()).map_err(corrupt)?,
            },
            Self::Notice {
                task: id,
                text,
                remedy,
            } => TaskActivity::Notice {
                task: task(id),
                text: text.clone(),
                remedy: remedy.as_ref().and_then(StoredNoticeRemedy::to_remedy),
            },
            Self::CommandOutput {
                task: id,
                command,
                text,
            } => TaskActivity::CommandOutput {
                task: task(id),
                command: command.clone(),
                text: text.clone(),
            },
            Self::QuestionsAnswered {
                task: id,
                call,
                questions,
                declined,
            } => TaskActivity::QuestionsAnswered {
                task: task(id),
                call: call.clone(),
                questions: questions
                    .iter()
                    .map(StoredAnsweredQuestion::to_question)
                    .collect(),
                declined: *declined,
            },
            Self::Unknown => return Ok(None),
        }))
    }
}

impl StoredAuthor {
    fn from_author(author: Author) -> Self {
        match author {
            Author::User => Self::User,
            Author::Claude => Self::Claude,
        }
    }

    fn to_author(self) -> Author {
        match self {
            Self::User => Author::User,
            Self::Claude => Author::Claude,
        }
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

fn to_folder(path: &Path) -> Result<Folder, Corrupt> {
    Folder::new(path).map_err(corrupt)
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
        }
    }

    pub fn to_project(&self) -> Result<Project, Corrupt> {
        let project = Project::new(ProjectId::from_uuid(self.id), to_name(&self.name)?);
        Ok(to_folders(&self.folders)?
            .into_iter()
            .fold(project, Project::with_folder))
    }
}

impl StoredTask {
    fn from_task(task: &Task) -> Self {
        Self {
            id: task.id().uuid(),
            claude_session: task.claude_session().uuid(),
            project: task.project().map(ProjectId::uuid),
            folders: folder_paths(task.own_folders()),
            access: StoredAccess::from_access(task.access()),
            approval_mode: StoredApprovalMode::from_mode(task.approval_mode()),
            model: task.model().map(|model| model.as_str().to_owned()),
            thinking_level: task.thinking_level().map(|level| level.word().to_owned()),
        }
    }

    pub fn to_task(&self) -> Result<Task, Corrupt> {
        let task = Task::new(
            TaskId::from_uuid(self.id),
            ClaudeSessionId::from_uuid(self.claude_session),
            self.access.to_access()?,
            self.approval_mode.to_mode(),
        );
        let task = match self.project {
            Some(project) => task.in_project(ProjectId::from_uuid(project)),
            None => task,
        }
        .with_model(to_model(self.model.as_deref())?)
        .with_thinking_level(to_thinking_level(self.thinking_level.as_deref())?);
        Ok(to_folders(&self.folders)?
            .into_iter()
            .fold(task, Task::with_folder))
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
        }
    }

    fn to_mode(self) -> ApprovalMode {
        match self {
            Self::Ask => ApprovalMode::Ask,
            Self::Auto => ApprovalMode::Auto,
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
