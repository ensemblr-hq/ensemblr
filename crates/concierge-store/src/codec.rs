//! How events and projected records are written down.
//!
//! The log is replicated between Machines and outlives any one version of
//! Concierge, so its format is spelled out here instead of following the
//! domain types. A change to `concierge-core` changes these conversions,
//! never the JSON already on disk.

use std::fmt;
use std::path::{Path, PathBuf};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, ClaudeSessionId, Folder, Grant,
    MachineId, Name, Output, OutputChange, Project, ProjectId, Run, RunCause, RunId, Schedule,
    Task, TaskDefinition, TaskId, Trigger, TriggerKind,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::event::{Author, AutomationEvent, Event, ProjectEvent, TaskActivity, TaskEvent};

/// Stored data that doesn't decode into the domain: bad JSON, or a value
/// the domain refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Corrupt(pub(crate) String);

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
pub(crate) enum StoredEvent {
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
pub(crate) enum StoredProjectEvent {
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
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum StoredTaskEvent {
    Created {
        task: StoredTask,
    },
    Renamed {
        task: Uuid,
        title: String,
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
    Archived {
        task: Uuid,
    },
    Unarchived {
        task: Uuid,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum StoredActivity {
    Message {
        task: Uuid,
        author: StoredAuthor,
        text: String,
    },
    ToolCalled {
        task: Uuid,
        call: String,
        tool: String,
        input: String,
    },
    ToolFinished {
        task: Uuid,
        call: String,
        output: String,
        failed: bool,
    },
    OutputRecorded {
        task: Uuid,
        path: PathBuf,
        change: StoredOutputChange,
    },
    Notice {
        task: Uuid,
        text: String,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum StoredAutomationEvent {
    Saved {
        automation: StoredAutomation,
    },
    Deleted {
        automation: Uuid,
    },
    RunStarted {
        run: StoredRun,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredProject {
    pub(crate) id: Uuid,
    pub(crate) name: String,
    pub(crate) folders: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredTask {
    pub(crate) id: Uuid,
    pub(crate) claude_session: Uuid,
    pub(crate) project: Option<Uuid>,
    pub(crate) folders: Vec<PathBuf>,
    pub(crate) access: StoredAccess,
    pub(crate) approval_mode: StoredApprovalMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredAccess {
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
pub(crate) enum StoredApprovalMode {
    Ask,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StoredAuthor {
    User,
    Claude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StoredOutputChange {
    Created,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredAutomation {
    pub(crate) id: Uuid,
    name: String,
    prompt: String,
    project: Option<Uuid>,
    folders: Vec<PathBuf>,
    access: StoredAccess,
    approval_mode: StoredApprovalMode,
    trigger: StoredTrigger,
    home_machine: Uuid,
}

impl StoredAutomation {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredTrigger {
    Schedule { cron: String },
    WatchedFolder { folder: PathBuf },
    LocalWebhook,
    LoginOrWake,
    TerminalCommand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredTriggerKind {
    Schedule,
    WatchedFolder,
    LocalWebhook,
    LoginOrWake,
    TerminalCommand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredRun {
    pub(crate) id: Uuid,
    pub(crate) automation: Uuid,
    pub(crate) task: Uuid,
    cause: StoredRunCause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredRunCause {
    Trigger { trigger: StoredTriggerKind },
    RunNow,
}

/// `value` as JSON.
pub(crate) fn to_json<T: Serialize>(value: &T) -> Result<String, Corrupt> {
    serde_json::to_string(value).map_err(corrupt)
}

/// `json` read back.
pub(crate) fn from_json<T: for<'de> Deserialize<'de>>(json: &str) -> Result<T, Corrupt> {
    serde_json::from_str(json).map_err(corrupt)
}

impl StoredEvent {
    pub(crate) fn from_event(event: &Event) -> Self {
        match event {
            Event::Project(event) => Self::Project(StoredProjectEvent::from_event(event)),
            Event::Task(event) => Self::Task(StoredTaskEvent::from_event(event)),
            Event::Activity(activity) => Self::Activity(StoredActivity::from_activity(activity)),
            Event::Automation(event) => Self::Automation(StoredAutomationEvent::from_event(event)),
        }
    }

    /// The event this stands for, or `None` for a group or kind this version
    /// doesn't know.
    pub(crate) fn to_event(&self) -> Result<Option<Event>, Corrupt> {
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
            TaskEvent::Archived { .. } => Self::Archived { task: id },
            TaskEvent::Unarchived { .. } => Self::Unarchived { task: id },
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
            Self::Archived { task: id } => Ok(TaskEvent::Archived { task: task(id) }),
            Self::Unarchived { task: id } => Ok(TaskEvent::Unarchived { task: task(id) }),
            Self::Unknown => return Ok(None),
        }
        .map(Some)
    }
}

impl StoredActivity {
    fn from_activity(activity: &TaskActivity) -> Self {
        let task = activity.task().uuid();
        match activity {
            TaskActivity::Message { author, text, .. } => Self::Message {
                task,
                author: StoredAuthor::from_author(*author),
                text: text.clone(),
            },
            TaskActivity::ToolCalled {
                call, tool, input, ..
            } => Self::ToolCalled {
                task,
                call: call.clone(),
                tool: tool.clone(),
                input: input.clone(),
            },
            TaskActivity::ToolFinished {
                call,
                output,
                failed,
                ..
            } => Self::ToolFinished {
                task,
                call: call.clone(),
                output: output.clone(),
                failed: *failed,
            },
            TaskActivity::OutputRecorded { output, .. } => Self::OutputRecorded {
                task,
                path: output.path().to_owned(),
                change: StoredOutputChange::from_change(output.change()),
            },
            TaskActivity::Notice { text, .. } => Self::Notice {
                task,
                text: text.clone(),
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
            } => TaskActivity::Message {
                task: task(id),
                author: author.to_author(),
                text: text.clone(),
            },
            Self::ToolCalled {
                task: id,
                call,
                tool,
                input,
            } => TaskActivity::ToolCalled {
                task: task(id),
                call: call.clone(),
                tool: tool.clone(),
                input: input.clone(),
            },
            Self::ToolFinished {
                task: id,
                call,
                output,
                failed,
            } => TaskActivity::ToolFinished {
                task: task(id),
                call: call.clone(),
                output: output.clone(),
                failed: *failed,
            },
            Self::OutputRecorded {
                task: id,
                path,
                change,
            } => TaskActivity::OutputRecorded {
                task: task(id),
                output: Output::new(path.clone(), change.to_change()).map_err(corrupt)?,
            },
            Self::Notice { task: id, text } => TaskActivity::Notice {
                task: task(id),
                text: text.clone(),
            },
            Self::Unknown => return Ok(None),
        }))
    }
}

impl StoredAutomationEvent {
    fn from_event(event: &AutomationEvent) -> Self {
        match event {
            AutomationEvent::Saved(automation) => Self::Saved {
                automation: StoredAutomation::from_automation(automation),
            },
            AutomationEvent::Deleted { automation } => Self::Deleted {
                automation: automation.uuid(),
            },
            AutomationEvent::RunStarted(run) => Self::RunStarted {
                run: StoredRun::from_run(*run),
            },
        }
    }

    fn to_event(&self) -> Result<Option<AutomationEvent>, Corrupt> {
        Ok(Some(match self {
            Self::Saved { automation } => AutomationEvent::Saved(automation.to_automation()?),
            Self::Deleted { automation } => AutomationEvent::Deleted {
                automation: AutomationId::from_uuid(*automation),
            },
            Self::RunStarted { run } => AutomationEvent::RunStarted(run.to_run()),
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
pub(crate) fn attach(paths: &[PathBuf], path: PathBuf) -> Vec<PathBuf> {
    if paths.contains(&path) {
        paths.to_vec()
    } else {
        paths.iter().cloned().chain([path]).collect()
    }
}

/// `paths` without `path`.
pub(crate) fn detach(paths: &[PathBuf], path: &Path) -> Vec<PathBuf> {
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

    pub(crate) fn to_project(&self) -> Result<Project, Corrupt> {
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
        }
    }

    pub(crate) fn to_task(&self) -> Result<Task, Corrupt> {
        let task = Task::new(
            TaskId::from_uuid(self.id),
            ClaudeSessionId::from_uuid(self.claude_session),
            self.access.to_access()?,
            self.approval_mode.to_mode(),
        );
        let task = match self.project {
            Some(project) => task.in_project(ProjectId::from_uuid(project)),
            None => task,
        };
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

    pub(crate) fn to_change(self) -> OutputChange {
        match self {
            Self::Created => OutputChange::Created,
            Self::Changed => OutputChange::Changed,
        }
    }

    /// How the outputs table spells it.
    pub(crate) fn as_sql(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Changed => "changed",
        }
    }

    pub(crate) fn from_sql(spelled: &str) -> Result<Self, Corrupt> {
        match spelled {
            "created" => Ok(Self::Created),
            "changed" => Ok(Self::Changed),
            other => Err(corrupt(format!("unknown Output change {other:?}"))),
        }
    }

    /// What the file is to its Task after a further `later` change. A file
    /// the Task created stays created however often it changes afterwards.
    pub(crate) fn then(self, later: Self) -> Self {
        match self {
            Self::Created => Self::Created,
            Self::Changed => later,
        }
    }
}

impl StoredAutomation {
    fn from_automation(automation: &Automation) -> Self {
        let definition = automation.definition();
        Self {
            id: automation.id().uuid(),
            name: automation.name().as_str().to_owned(),
            prompt: definition.prompt().to_owned(),
            project: definition.project().map(ProjectId::uuid),
            folders: folder_paths(definition.folders()),
            access: StoredAccess::from_access(definition.access()),
            approval_mode: StoredApprovalMode::from_mode(definition.approval_mode()),
            trigger: StoredTrigger::from_trigger(automation.trigger()),
            home_machine: automation.home_machine().uuid(),
        }
    }

    pub(crate) fn to_automation(&self) -> Result<Automation, Corrupt> {
        let definition = TaskDefinition::new(
            self.prompt.clone(),
            self.access.to_access()?,
            self.approval_mode.to_mode(),
        )
        .map_err(corrupt)?;
        let definition = match self.project {
            Some(project) => definition.in_project(ProjectId::from_uuid(project)),
            None => definition,
        };
        let definition = to_folders(&self.folders)?
            .into_iter()
            .fold(definition, TaskDefinition::with_folder);
        Ok(Automation::new(
            AutomationId::from_uuid(self.id),
            to_name(&self.name)?,
            definition,
            self.trigger.to_trigger()?,
            MachineId::from_uuid(self.home_machine),
        ))
    }
}

impl StoredTrigger {
    fn from_trigger(trigger: &Trigger) -> Self {
        match trigger {
            Trigger::Schedule(schedule) => Self::Schedule {
                cron: schedule.cron().to_owned(),
            },
            Trigger::WatchedFolder(folder) => Self::WatchedFolder {
                folder: folder.path().to_owned(),
            },
            Trigger::LocalWebhook => Self::LocalWebhook,
            Trigger::LoginOrWake => Self::LoginOrWake,
            Trigger::TerminalCommand => Self::TerminalCommand,
        }
    }

    fn to_trigger(&self) -> Result<Trigger, Corrupt> {
        Ok(match self {
            Self::Schedule { cron } => Trigger::Schedule(Schedule::new(cron.clone())),
            Self::WatchedFolder { folder } => Trigger::WatchedFolder(to_folder(folder)?),
            Self::LocalWebhook => Trigger::LocalWebhook,
            Self::LoginOrWake => Trigger::LoginOrWake,
            Self::TerminalCommand => Trigger::TerminalCommand,
        })
    }
}

impl StoredTriggerKind {
    fn from_kind(kind: TriggerKind) -> Self {
        match kind {
            TriggerKind::Schedule => Self::Schedule,
            TriggerKind::WatchedFolder => Self::WatchedFolder,
            TriggerKind::LocalWebhook => Self::LocalWebhook,
            TriggerKind::LoginOrWake => Self::LoginOrWake,
            TriggerKind::TerminalCommand => Self::TerminalCommand,
        }
    }

    fn to_kind(self) -> TriggerKind {
        match self {
            Self::Schedule => TriggerKind::Schedule,
            Self::WatchedFolder => TriggerKind::WatchedFolder,
            Self::LocalWebhook => TriggerKind::LocalWebhook,
            Self::LoginOrWake => TriggerKind::LoginOrWake,
            Self::TerminalCommand => TriggerKind::TerminalCommand,
        }
    }
}

impl StoredRun {
    fn from_run(run: Run) -> Self {
        Self {
            id: run.id().uuid(),
            automation: run.automation().uuid(),
            task: run.task().uuid(),
            cause: match run.cause() {
                RunCause::Trigger(kind) => StoredRunCause::Trigger {
                    trigger: StoredTriggerKind::from_kind(kind),
                },
                RunCause::RunNow => StoredRunCause::RunNow,
            },
        }
    }

    pub(crate) fn to_run(self) -> Run {
        Run::new(
            RunId::from_uuid(self.id),
            AutomationId::from_uuid(self.automation),
            TaskId::from_uuid(self.task),
            match self.cause {
                StoredRunCause::Trigger { trigger } => RunCause::Trigger(trigger.to_kind()),
                StoredRunCause::RunNow => RunCause::RunNow,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{
        Access, AccessLevel, ApprovalMode, ClaudeSessionId, Folder, Grant, Task, TaskId,
    };
    use uuid::Uuid;

    use super::{StoredEvent, from_json, to_json};
    use crate::event::{Event, TaskActivity, TaskEvent};

    fn task() -> Task {
        let access = Access::new(AccessLevel::FullAccess)
            .with_grant(Grant::ComputerUse)
            .unwrap();
        Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            ClaudeSessionId::from_uuid(Uuid::from_u128(2)),
            access,
            ApprovalMode::Auto,
        )
        .with_folder(Folder::new("/home/me/notes").unwrap())
    }

    fn round_trip(event: &Event) -> Option<Event> {
        let json = to_json(&StoredEvent::from_event(event)).unwrap();
        from_json::<StoredEvent>(&json).unwrap().to_event().unwrap()
    }

    #[test]
    fn an_event_survives_a_round_trip_through_json() {
        let event = Event::Task(TaskEvent::Created(task()));

        assert_eq!(round_trip(&event), Some(event));
    }

    #[test]
    fn a_notice_survives_a_round_trip_through_json() {
        let event = Event::Activity(TaskActivity::Notice {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
            text: "MCP server ledger did not start".to_owned(),
        });

        assert_eq!(round_trip(&event), Some(event));
    }

    #[test]
    fn the_json_names_the_group_and_the_kind_of_event() {
        let event = Event::Task(TaskEvent::Archived {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
        });

        let json = to_json(&StoredEvent::from_event(&event)).unwrap();

        assert_eq!(
            json,
            r#"{"group":"task","kind":"archived","task":"00000000-0000-0000-0000-000000000001"}"#
        );
    }

    #[test]
    fn a_group_or_kind_from_a_newer_version_reads_as_unknown() {
        let new_kind: StoredEvent =
            from_json(r#"{"group":"task","kind":"pinned","task":"x"}"#).unwrap();
        let new_group: StoredEvent = from_json(r#"{"group":"calendar","kind":"x"}"#).unwrap();

        assert_eq!(new_kind.to_event().unwrap(), None);
        assert_eq!(new_group.to_event().unwrap(), None);
    }

    #[test]
    fn a_value_the_domain_refuses_is_corrupt() {
        let json = r#"{"group":"task","kind":"renamed","task":"00000000-0000-0000-0000-000000000001","title":"  "}"#;
        let back: StoredEvent = from_json(json).unwrap();

        assert!(back.to_event().is_err());
    }
}
