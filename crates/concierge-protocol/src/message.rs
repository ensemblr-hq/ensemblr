//! What goes over a connection once the handshake is done.

use std::fmt;
use std::path::PathBuf;

use concierge_core::{AccessLevel, ApprovalMode, AutomationId, Grant, ProjectId, TaskId};
use serde::{Deserialize, Serialize};

use crate::automation::{AutomationInfo, AutomationSpec, RunInfo};
use crate::claude::ClaudeStatus;
use crate::computer_use::ComputerUseState;
pub use crate::failure::{Failure, FailureKind};
use crate::grant::GrantStatus;
use crate::project::{OutputInfo, ProjectInfo};
use crate::search::SearchHit;
use crate::task::{
    Entry, HistoryCursor, HistoryPage, PermissionAnswer, PermissionPrompt, Resolution, TaskInfo,
    TaskState, TaskStatus, TurnOutcome,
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

/// The Access level a Task gets when its request names none.
const fn full_access() -> AccessLevel {
    AccessLevel::FullAccess
}

/// What a client can ask the daemon for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Every Task, the most recently active first. Answered with
    /// [`Response::Tasks`].
    ListTasks {
        /// Whether to include archived Tasks.
        #[serde(default)]
        archived: bool,
    },
    /// Starts a new Task. Answered with [`Response::Task`]. Its `claude`
    /// starts with the first message.
    CreateTask {
        /// The Task's Access level. Full access when absent.
        #[serde(default = "full_access", with = "wire::access_level")]
        access: AccessLevel,
        /// The Task's Approval mode.
        #[serde(with = "wire::approval_mode")]
        approval_mode: ApprovalMode,
        /// The Project the Task belongs to, if any. It runs in the
        /// Project's directory and gets its Folders, Instructions and
        /// Memory.
        #[serde(default, with = "wire::optional_id")]
        project: Option<ProjectId>,
        /// Folders to attach to the Task itself, as absolute paths.
        #[serde(default)]
        folders: Vec<PathBuf>,
        /// Grants to switch on from the start. Each needs the Access level
        /// to permit it, or the request fails with
        /// [`FailureKind::GrantNeedsHigherAccess`].
        #[serde(default, with = "wire::grants")]
        grants: Vec<Grant>,
    },
    /// Attaches a Folder to a Task. Its `claude` picks the Folder up from
    /// the next message on.
    AttachFolder {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The Folder, as an absolute path to a directory.
        path: PathBuf,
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
    /// [`Response::Outputs`].
    Outputs {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Every Project, by name. Answered with [`Response::Projects`].
    ListProjects,
    /// Makes a Project. Answered with [`Response::Project`].
    CreateProject {
        /// Its name.
        name: String,
        /// The Folders it starts with, as absolute paths.
        #[serde(default)]
        folders: Vec<PathBuf>,
    },
    /// Renames a Project. Its directory, and so its Memory, stays where it
    /// is. Answered with [`Response::Project`].
    RenameProject {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// Its new name.
        name: String,
    },
    /// Attaches a Folder to a Project, so every Task in it gets the Folder.
    /// Answered with [`Response::Project`].
    AttachProjectFolder {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The Folder, as an absolute path to a directory.
        path: PathBuf,
    },
    /// Detaches a Folder from a Project. Answered with
    /// [`Response::Project`].
    DetachProjectFolder {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
        /// The Folder, as it was attached.
        path: PathBuf,
    },
    /// Makes sure a Project's Instructions file exists and says where it
    /// is, so the client can open it in the user's editor. Answered with
    /// [`Response::Instructions`].
    OpenInstructions {
        /// The Project.
        #[serde(with = "wire::id")]
        project: ProjectId,
    },
    /// Every Automation, by name. Answered with [`Response::Automations`].
    ListAutomations,
    /// Makes an Automation, with its Home machine this Machine and, for a
    /// webhook Trigger, a secret of the daemon's making. Answered with
    /// [`Response::Automation`].
    CreateAutomation {
        /// What the user chose.
        spec: AutomationSpec,
    },
    /// Replaces what the user edits in an Automation. A webhook keeps its
    /// secret unless the Trigger changed kind. Answered with
    /// [`Response::Automation`].
    UpdateAutomation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
        /// What it becomes.
        spec: AutomationSpec,
    },
    /// Deletes an Automation. Its Runs, and the Tasks they are, stay.
    DeleteAutomation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// Makes up a new secret for an Automation's webhook, so the old one
    /// stops working. Answered with [`Response::Automation`].
    RotateWebhookSecret {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// An Automation's latest Runs, newest first. Answered with
    /// [`Response::Runs`].
    AutomationRuns {
        /// The Automation. It may be deleted: its Runs stay.
        #[serde(with = "wire::id")]
        automation: AutomationId,
        /// The most Runs to return. The daemon caps it.
        limit: u32,
    },
    /// "Run now": starts a Run of an Automation, whatever its Trigger is.
    /// Answered with [`Response::Run`] once the Run's Task has the prompt.
    RunAutomationNow {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// The terminal-command Trigger, `concierge run <automation>`: starts a
    /// Run of an Automation whose Trigger is the terminal command, and
    /// refuses any other. Answered with [`Response::Run`].
    TriggerAutomation {
        /// The Automation.
        #[serde(with = "wire::id")]
        automation: AutomationId,
    },
    /// Sends the user's next message to a Task. Answered with
    /// [`Response::Done`] once the message is in the Task's history.
    SendMessage {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
        /// The message.
        text: String,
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
    /// A page of a Task's history. Answered with [`Response::History`].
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
    /// Subscribes to one Task. Answered with [`Response::TaskSubscribed`],
    /// then every change arrives as an [`Update`] under this request's id.
    SubscribeTask {
        /// The Task.
        #[serde(with = "wire::id")]
        task: TaskId,
    },
    /// Subscribes to the list of Tasks. Answered with
    /// [`Response::TaskListSubscribed`], then every Task that changes
    /// arrives as an [`Update::TaskChanged`] under this request's id.
    SubscribeTaskList,
    /// Searches every Task's history. Answered with
    /// [`Response::SearchResults`].
    Search {
        /// What to look for, as the user typed it.
        query: String,
        /// The most hits to return. The daemon caps it.
        limit: u32,
    },
    /// Asks whether the user's `claude` can run Tasks. Answered with
    /// [`Response::Claude`].
    CheckClaude,
    /// Asks whether each Grant can work on this machine. Answered with
    /// [`Response::Grants`].
    CheckGrants,
    /// Asks the daemon to restart, so an upgraded binary replaces the one
    /// that runs. Answered with [`Response::Restarting`] at once; the daemon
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
    /// Answered with [`Response::Done`], whether or not one waited.
    CancelRestart,
    /// Registers an overlay host for Computer use. Answered with
    /// [`Response::ComputerUseSubscribed`]; see [`ComputerUseState`] for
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

/// A successful answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    /// The request did what it asked.
    Done,
    /// Tasks, the most recently active first.
    Tasks {
        /// The Tasks.
        tasks: Vec<TaskInfo>,
    },
    /// One Task.
    Task {
        /// The Task.
        task: TaskInfo,
    },
    /// A page of history.
    History {
        /// The page.
        page: HistoryPage,
    },
    /// A Task subscription is open.
    TaskSubscribed {
        /// The Task's state as the subscription starts.
        state: TaskState,
    },
    /// A Task list subscription is open.
    TaskListSubscribed {
        /// The Tasks as the subscription starts, the most recently active
        /// first, archived ones included.
        tasks: Vec<TaskInfo>,
    },
    /// What a search found, the best matches first.
    SearchResults {
        /// The matches.
        hits: Vec<SearchHit>,
    },
    /// What the daemon found out about the user's `claude`.
    Claude {
        /// Whether it can run Tasks.
        status: ClaudeStatus,
    },
    /// Whether each Grant can work on this machine.
    Grants {
        /// One status per Grant.
        statuses: Vec<GrantStatus>,
    },
    /// The daemon will restart.
    Restarting {
        /// How many Tasks it waits for: those working or waiting for an
        /// answer when it was asked. Zero when it stops at once.
        waiting: u32,
    },
    /// This client is an overlay host for Computer use.
    ComputerUseSubscribed {
        /// What waits and shows as the subscription starts.
        state: ComputerUseState,
    },
    /// The files a Task created or changed.
    Outputs {
        /// The files, by path.
        outputs: Vec<OutputInfo>,
    },
    /// Projects, by name.
    Projects {
        /// The Projects.
        projects: Vec<ProjectInfo>,
    },
    /// One Project.
    Project {
        /// The Project.
        project: ProjectInfo,
    },
    /// Automations, by name.
    Automations {
        /// The Automations.
        automations: Vec<AutomationInfo>,
    },
    /// One Automation.
    Automation {
        /// The Automation. Boxed: it is the largest answer by far.
        automation: Box<AutomationInfo>,
    },
    /// An Automation's Runs, newest first.
    Runs {
        /// The Runs.
        runs: Vec<RunInfo>,
    },
    /// One Run.
    Run {
        /// The Run.
        run: RunInfo,
    },
    /// Where a Project's Instructions are.
    Instructions {
        /// The file. It exists, possibly empty.
        path: PathBuf,
    },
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
    /// Claude asks before using a tool.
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
mod tests {
    use concierge_core::{
        AccessLevel, ApprovalMode, AutomationId, Grant, MachineId, OutputChange, ProjectId, TaskId,
    };
    use serde_json::{Value, json};

    use super::{
        ClaudeStatus, ClientFrame, Failure, FailureKind, Outcome, Request, RequestId, Response,
        ServerFrame, Update,
    };
    use crate::automation::{AutomationSpec, TriggerSpec};
    use crate::project::{OutputInfo, ProjectInfo};
    use crate::search::{SearchHit, SnippetPart};
    use crate::task::{
        Author, Entry, EntryId, EntryKind, PermissionAnswer, TaskInfo, TaskStatus, TurnOutcome,
    };

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";
    const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";
    const AUTOMATION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";

    fn round_trip<T>(value: &T) -> Value
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_value(value).unwrap();
        let back: T = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(&back, value);
        json
    }

    fn task() -> TaskId {
        TASK.parse().unwrap()
    }

    fn project() -> ProjectId {
        PROJECT.parse().unwrap()
    }

    fn automation() -> AutomationId {
        AUTOMATION.parse().unwrap()
    }

    fn spec() -> AutomationSpec {
        AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: Some(project()),
            folders: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::TerminalCommand,
        }
    }

    #[test]
    fn a_task_created_without_a_project_or_folders_gets_neither() {
        let request: Request =
            serde_json::from_value(json!({"type": "create_task", "approval_mode": "ask"})).unwrap();

        assert_eq!(
            request,
            Request::CreateTask {
                access: AccessLevel::FullAccess,
                approval_mode: ApprovalMode::Ask,
                project: None,
                folders: Vec::new(),
                grants: Vec::new(),
            }
        );
    }

    #[test]
    fn a_tasks_access_level_is_written_as_a_word() {
        let request = Request::CreateTask {
            access: AccessLevel::FolderAccess,
            approval_mode: ApprovalMode::Ask,
            project: None,
            folders: Vec::new(),
            grants: Vec::new(),
        };

        let json = round_trip(&request);

        assert_eq!(json["access"], json!("folder_access"));
    }

    #[test]
    fn a_tasks_project_is_its_id_or_null() {
        let in_project = round_trip(&Request::CreateTask {
            access: AccessLevel::FullAccess,
            approval_mode: ApprovalMode::Auto,
            project: Some(project()),
            folders: Vec::new(),
            grants: Vec::new(),
        });
        let alone = round_trip(&Request::CreateTask {
            access: AccessLevel::FullAccess,
            approval_mode: ApprovalMode::Auto,
            project: None,
            folders: Vec::new(),
            grants: Vec::new(),
        });

        assert_eq!(in_project["project"], json!(PROJECT));
        assert_eq!(alone["project"], Value::Null);
    }

    #[test]
    fn a_restart_request_waits_unless_it_says_now() {
        let waits: Request = serde_json::from_value(json!({"type": "restart_when_idle"})).unwrap();
        let now = round_trip(&Request::RestartWhenIdle { now: true });

        assert_eq!(waits, Request::RestartWhenIdle { now: false });
        assert_eq!(now, json!({"type": "restart_when_idle", "now": true}));
        assert_eq!(
            round_trip(&Request::CancelRestart),
            json!({"type": "cancel_restart"})
        );
        assert_eq!(
            round_trip(&Response::Restarting { waiting: 2 }),
            json!({"type": "restarting", "waiting": 2})
        );
    }

    #[test]
    fn project_and_output_responses_survive_the_wire() {
        let responses = [
            Response::Projects {
                projects: vec![ProjectInfo {
                    id: project(),
                    name: "Taxes".to_owned(),
                    folders: vec!["/home/ada/Taxes".into()],
                }],
            },
            Response::Instructions {
                path: "/home/ada/.local/share/concierge/projects/p/CLAUDE.md".into(),
            },
        ];
        for response in responses {
            round_trip(&response);
        }
        let outputs = round_trip(&Response::Outputs {
            outputs: vec![OutputInfo {
                path: "/home/ada/report.md".into(),
                change: OutputChange::Created,
            }],
        });
        assert_eq!(outputs["outputs"][0]["change"], json!("created"));
    }

    #[test]
    fn a_request_names_its_type_and_writes_domain_values_as_words() {
        let frame = ClientFrame {
            id: RequestId(3),
            request: Request::SetApprovalMode {
                task: task(),
                approval_mode: ApprovalMode::Auto,
            },
        };

        assert_eq!(
            round_trip(&frame),
            json!({
                "id": 3,
                "request": {"type": "set_approval_mode", "task": TASK, "approval_mode": "auto"},
            })
        );
    }

    #[test]
    fn every_request_survives_the_wire() {
        let requests = [
            Request::ListTasks { archived: true },
            Request::CreateTask {
                access: AccessLevel::Sandboxed,
                approval_mode: ApprovalMode::Ask,
                project: Some(project()),
                folders: vec!["/home/ada/Taxes".into()],
                grants: Vec::new(),
            },
            Request::AttachFolder {
                task: task(),
                path: "/home/ada/Taxes".into(),
            },
            Request::DetachFolder {
                task: task(),
                path: "/home/ada/Taxes".into(),
            },
            Request::Outputs { task: task() },
            Request::ListProjects,
            Request::CreateProject {
                name: "Taxes".to_owned(),
                folders: vec!["/home/ada/Taxes".into()],
            },
            Request::RenameProject {
                project: project(),
                name: "Taxes 2026".to_owned(),
            },
            Request::AttachProjectFolder {
                project: project(),
                path: "/home/ada/Receipts".into(),
            },
            Request::DetachProjectFolder {
                project: project(),
                path: "/home/ada/Receipts".into(),
            },
            Request::OpenInstructions { project: project() },
            Request::ListAutomations,
            Request::CreateAutomation { spec: spec() },
            Request::UpdateAutomation {
                automation: automation(),
                spec: spec(),
            },
            Request::DeleteAutomation {
                automation: automation(),
            },
            Request::RotateWebhookSecret {
                automation: automation(),
            },
            Request::AutomationRuns {
                automation: automation(),
                limit: 20,
            },
            Request::RunAutomationNow {
                automation: automation(),
            },
            Request::TriggerAutomation {
                automation: automation(),
            },
            Request::SendMessage {
                task: task(),
                text: "hello".to_owned(),
            },
            Request::Interrupt { task: task() },
            Request::AnswerPermission {
                task: task(),
                request: "r1".to_owned(),
                answer: PermissionAnswer::Deny { message: None },
            },
            Request::SetAccessLevel {
                task: task(),
                access: AccessLevel::HomeAccess,
            },
            Request::Archive { task: task() },
            Request::Unarchive { task: task() },
            Request::History {
                task: task(),
                before: None,
                limit: 50,
            },
            Request::SubscribeTask { task: task() },
            Request::SubscribeTaskList,
            Request::Search {
                query: "invoice".to_owned(),
                limit: 20,
            },
            Request::CheckClaude,
            Request::Unsubscribe {
                subscription: RequestId(1),
            },
        ];
        for request in requests {
            round_trip(&ClientFrame {
                id: RequestId(1),
                request,
            });
        }
    }

    #[test]
    fn listing_tasks_leaves_the_archive_out_unless_asked() {
        let request: Request = serde_json::from_value(json!({"type": "list_tasks"})).unwrap();

        assert_eq!(request, Request::ListTasks { archived: false });
    }

    #[test]
    fn a_response_carries_its_request_id_and_an_ok_or_an_err() {
        let ok = ServerFrame::Response {
            id: RequestId(4),
            outcome: Outcome::Ok(Response::Done),
        };
        let err = ServerFrame::Response {
            id: RequestId(5),
            outcome: Outcome::Err(Failure::new(FailureKind::UnknownTask, "no such task")),
        };

        assert_eq!(
            round_trip(&ok),
            json!({"frame": "response", "id": 4, "outcome": {"ok": {"type": "done"}}})
        );
        assert_eq!(
            round_trip(&err),
            json!({
                "frame": "response",
                "id": 5,
                "outcome": {"err": {"kind": "unknown_task", "message": "no such task"}},
            })
        );
    }

    #[test]
    fn updates_survive_the_wire() {
        let info = TaskInfo {
            id: task(),
            title: Some("Hello".to_owned()),
            archived: false,
            project: Some(project()),
            folders: vec!["/home/ada/Bank".into()],
            access: AccessLevel::FullAccess,
            grants: vec![Grant::BrowserControl],
            approval_mode: ApprovalMode::Ask,
            status: TaskStatus::Failed {
                message: "claude exited".to_owned(),
            },
            created: 1,
            last_activity: 2,
        };
        let entry = |sequence, kind| Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence,
            },
            at: 3,
            kind,
        };
        let updates = [
            Update::Entry {
                entry: entry(
                    9,
                    EntryKind::Message {
                        author: Author::Claude,
                        text: "Hi".to_owned(),
                    },
                ),
            },
            Update::Entry {
                entry: entry(
                    10,
                    EntryKind::Output {
                        path: "/home/ada/report.md".into(),
                        change: OutputChange::Changed,
                    },
                ),
            },
            Update::Entry {
                entry: entry(
                    11,
                    EntryKind::Notice {
                        text: "MCP server notes did not start".to_owned(),
                    },
                ),
            },
            Update::Text {
                delta: "Hi".to_owned(),
            },
            Update::TurnFinished {
                outcome: TurnOutcome::Interrupted,
            },
            Update::TaskChanged { task: info },
        ];
        for update in updates {
            round_trip(&ServerFrame::Update {
                subscription: RequestId(2),
                update,
            });
        }
    }

    #[test]
    fn search_results_keep_their_shape() {
        let results = Response::SearchResults {
            hits: vec![SearchHit {
                task: task(),
                entry: EntryId {
                    machine: MACHINE.parse::<MachineId>().unwrap(),
                    sequence: 4,
                },
                at: 7,
                snippet: vec![
                    SnippetPart::Text("the ".to_owned()),
                    SnippetPart::Match("invoice".to_owned()),
                ],
            }],
        };

        assert_eq!(
            round_trip(&results),
            json!({
                "type": "search_results",
                "hits": [{
                    "task": TASK,
                    "entry": {"machine": MACHINE, "sequence": 4},
                    "at": 7,
                    "snippet": [
                        {"type": "text", "text": "the "},
                        {"type": "match", "text": "invoice"},
                    ],
                }],
            })
        );
    }

    #[test]
    fn the_claude_status_names_its_state() {
        let unknown = Response::Claude {
            status: ClaudeStatus::Unknown {
                message: "it timed out".to_owned(),
            },
        };

        assert_eq!(
            round_trip(&unknown),
            json!({
                "type": "claude",
                "status": {"state": "unknown", "message": "it timed out"},
            })
        );
        assert_eq!(
            round_trip(&Response::Claude {
                status: ClaudeStatus::LoggedOut
            }),
            json!({"type": "claude", "status": {"state": "logged_out"}})
        );
    }

    #[test]
    fn a_task_id_that_isnt_a_uuid_is_refused() {
        let result: Result<Request, _> =
            serde_json::from_value(json!({"type": "interrupt", "task": "not-a-uuid"}));

        assert!(result.is_err());
    }
}
