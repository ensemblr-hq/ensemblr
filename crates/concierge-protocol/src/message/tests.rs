//! The wire shape of every frame, request, response and update.

use std::path::PathBuf;

use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, Grant, MachineId, OutputChange, ProjectId, TaskId,
};
use serde_json::{Value, json};

use super::{ClientFrame, Failure, FailureKind, Outcome, RequestId, ServerFrame, Update};
use crate::account::{AccountMachine, AccountStatus, PendingSignIn, SignedInAccount};
use crate::automation::{AutomationSpec, RunCause, RunInfo, RunState, TriggerSpec};
use crate::claude::{ClaudeCheck, ClaudeStatus, SignInMethod, SignInProgress};
use crate::project::{
    InstructionsPreview, MemoryFile, OutputInfo, ProjectInfo, ProjectMemory, ProjectOutput,
    TaskDirectories,
};
use crate::question::{
    AnsweredQuestion, Question, QuestionAnswer, QuestionOption, QuestionPrompt, QuestionReply,
    QuestionResolution,
};
use crate::request::Request;
use crate::response::Response;
use crate::search::{SearchHit, SnippetPart};
use crate::task::{
    Author, ContextWindowUsage, Entry, EntryId, EntryKind, PermissionAnswer, TaskInfo, TaskStatus,
    TurnOutcome,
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
            access: None,
            approval_mode: Some(ApprovalMode::Ask),
            project: None,
            folders: Vec::new(),
            grants: None,
        }
    );
}

#[test]
fn a_task_created_without_an_access_level_or_approval_mode_leaves_both_to_the_daemon() {
    let request: Request = serde_json::from_value(json!({"type": "create_task"})).unwrap();
    let unnamed = Request::CreateTask {
        access: None,
        approval_mode: None,
        project: None,
        folders: Vec::new(),
        grants: None,
    };

    assert_eq!(request, unnamed);
    let json = round_trip(&unnamed);
    assert_eq!(json["access"], Value::Null);
    assert_eq!(json["approval_mode"], Value::Null);
}

#[test]
fn a_task_created_with_an_access_level_and_approval_mode_keeps_both() {
    let json = round_trip(&Request::CreateTask {
        access: Some(AccessLevel::HomeAccess),
        approval_mode: Some(ApprovalMode::Auto),
        project: None,
        folders: Vec::new(),
        grants: None,
    });

    assert_eq!(json["access"], json!("home_access"));
    assert_eq!(json["approval_mode"], json!("auto"));
}

#[test]
fn a_tasks_access_level_is_written_as_a_word() {
    let request = Request::CreateTask {
        access: Some(AccessLevel::FolderAccess),
        approval_mode: Some(ApprovalMode::Ask),
        project: None,
        folders: Vec::new(),
        grants: None,
    };

    let json = round_trip(&request);

    assert_eq!(json["access"], json!("folder_access"));
}

#[test]
fn a_tasks_project_is_its_id_or_null() {
    let in_project = round_trip(&Request::CreateTask {
        access: Some(AccessLevel::FullAccess),
        approval_mode: Some(ApprovalMode::Auto),
        project: Some(project()),
        folders: Vec::new(),
        grants: None,
    });
    let alone = round_trip(&Request::CreateTask {
        access: Some(AccessLevel::FullAccess),
        approval_mode: Some(ApprovalMode::Auto),
        project: None,
        folders: Vec::new(),
        grants: None,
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
        round_trip(&Request::RestartStatus),
        json!({"type": "restart_status"})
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
            work_file: false,
        }],
    });
    assert_eq!(outputs["outputs"][0]["change"], json!("created"));
}

#[test]
fn a_projects_outputs_memory_and_instructions_survive_the_wire() {
    let outputs = round_trip(&Response::ProjectOutputs {
        outputs: vec![ProjectOutput {
            task: task(),
            path: "/home/ada/Taxes/summary.pdf".into(),
            change: OutputChange::Changed,
            modified: Some(1_760_000_000_000),
        }],
    });
    assert_eq!(outputs["outputs"][0]["change"], json!("changed"));
    assert_eq!(outputs["outputs"][0]["task"], json!(task().to_string()));
    let memory = round_trip(&Response::Memory {
        memory: ProjectMemory {
            directory: "/home/ada/.claude/projects/p/memory".into(),
            files: vec![MemoryFile {
                path: "/home/ada/.claude/projects/p/memory/MEMORY.md".into(),
                description: None,
                modified: None,
            }],
        },
    });
    assert_eq!(memory["memory"]["files"][0]["description"], Value::Null);
    round_trip(&Response::InstructionsPreview {
        preview: InstructionsPreview {
            text: "Answer in German.".to_owned(),
            truncated: false,
        },
    });
}

#[test]
fn a_tasks_directories_survive_the_wire_and_a_missing_project_reads_as_none() {
    assert_eq!(
        round_trip(&Request::TaskDirectories { task: task() }),
        json!({"type": "task_directories", "task": TASK})
    );
    let in_project = Response::TaskDirectories {
        directories: TaskDirectories {
            scratch: "/data/scratch/t".into(),
            project: Some("/data/projects/p".into()),
        },
    };
    assert_eq!(
        round_trip(&in_project)["directories"]["project"],
        json!("/data/projects/p")
    );
    let alone: Response = serde_json::from_value(json!({
        "type": "task_directories",
        "directories": {"scratch": "/data/scratch/t"},
    }))
    .unwrap();
    assert_eq!(
        alone,
        Response::TaskDirectories {
            directories: TaskDirectories {
                scratch: "/data/scratch/t".into(),
                project: None,
            },
        }
    );
}

#[test]
fn an_output_from_a_daemon_that_doesnt_judge_work_files_is_an_output() {
    let info: OutputInfo =
        serde_json::from_value(json!({"path": "/home/ada/report.md", "change": "created"}))
            .unwrap();
    let kind: EntryKind = serde_json::from_value(
        json!({"type": "output", "path": "/home/ada/report.md", "change": "changed"}),
    )
    .unwrap();

    assert!(!info.work_file);
    assert!(
        matches!(
            kind,
            EntryKind::Output {
                work_file: false,
                ..
            }
        ),
        "{kind:?}"
    );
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
#[expect(
    clippy::too_many_lines,
    reason = "one line per request, so a new request can't be forgotten"
)]
fn every_request_survives_the_wire() {
    let requests = [
        Request::ListTasks { archived: true },
        Request::CreateTask {
            access: Some(AccessLevel::Sandboxed),
            approval_mode: Some(ApprovalMode::Ask),
            project: Some(project()),
            folders: vec!["/home/ada/Taxes".into()],
            grants: None,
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
        Request::TaskDirectories { task: task() },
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
        Request::PreviewInstructions { project: project() },
        Request::ProjectMemory { project: project() },
        Request::ProjectOutputs { project: project() },
        Request::SendMessage {
            task: task(),
            text: "hello".to_owned(),
            attachments: vec!["/home/ada/a.pdf".into()],
        },
        Request::SetModel {
            task: task(),
            model: Some("opus".to_owned()),
        },
        Request::SetModel {
            task: task(),
            model: None,
        },
        Request::FindFiles {
            task: task(),
            query: "rec".to_owned(),
            limit: 20,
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
        Request::PlaceTask {
            task: task(),
            next_to: task(),
            below: true,
        },
        Request::PlaceProject {
            project: project(),
            before: None,
        },
        Request::DeleteProject { project: project() },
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
    let more = automation_requests().into_iter().chain(storage_requests());
    for request in requests.into_iter().chain(more) {
        round_trip(&ClientFrame {
            id: RequestId(1),
            request,
        });
    }
}

/// The Account requests, for
/// [`account_requests_survive_the_wire_and_write_a_machine_as_its_id`].
fn account_requests() -> [Request; 6] {
    [
        Request::Account,
        Request::SendAccountCode {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
        },
        Request::SignInAccount {
            code: "012345".to_owned(),
        },
        Request::SignOutAccount { force: false },
        Request::SignOutAccount { force: true },
        Request::SignOutMachine {
            machine: MACHINE.parse().unwrap(),
        },
    ]
}

/// Deleting a Task and the Storage requests, for
/// [`every_request_survives_the_wire`].
fn storage_requests() -> [Request; 5] {
    [
        Request::DeleteTask {
            task: task(),
            trash: Vec::new(),
        },
        Request::DeleteTask {
            task: task(),
            trash: vec![PathBuf::from("/home/ada/notes.md")],
        },
        Request::Storage,
        Request::TaskStorage { task: task() },
        Request::TrashFiles {
            paths: vec![PathBuf::from("/data/scratch/t")],
        },
    ]
}

/// The Automation requests, for [`every_request_survives_the_wire`].
fn automation_requests() -> [Request; 11] {
    [
        Request::ListAutomations,
        Request::CreateAutomation {
            spec: spec(),
            connectors: None,
        },
        Request::UpdateAutomation {
            automation: automation(),
            spec: spec(),
            connectors: None,
        },
        Request::DeleteAutomation {
            automation: automation(),
        },
        Request::SetAutomationEnabled {
            automation: automation(),
            enabled: false,
        },
        Request::PlaceAutomation {
            automation: automation(),
            before: Some(automation()),
        },
        Request::RotateWebhookSecret {
            automation: automation(),
        },
        Request::AutomationRuns {
            automation: automation(),
            limit: 20,
        },
        Request::RunOfTask { task: task() },
        Request::RunAutomationNow {
            automation: automation(),
        },
        Request::TriggerAutomation {
            automation: automation(),
        },
    ]
}

#[test]
fn the_run_of_a_task_is_asked_for_by_task_and_answered_with_a_run_or_none() {
    assert_eq!(
        round_trip(&Request::RunOfTask { task: task() }),
        json!({"type": "run_of_task", "task": TASK})
    );
    assert_eq!(
        round_trip(&Response::RunOfTask { run: None }),
        json!({"type": "run_of_task", "run": null})
    );
    let run = RunInfo {
        id: "0190f0e2-6c1e-7b1a-9f00-0000000000c1".parse().unwrap(),
        automation: automation(),
        task: task(),
        cause: RunCause::RunNow,
        started: 5,
        title: None,
        task_deleted: true,
        status: TaskStatus::Idle,
        outcome: None,
        state: RunState::Interrupted,
    };

    let json = round_trip(&Response::RunOfTask { run: Some(run) });

    assert_eq!(json["run"]["task_deleted"], json!(true));
    assert_eq!(json["run"]["state"], json!("interrupted"));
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

/// A Task in a Project with every field set, whose `claude` failed.
fn failed_task_info() -> TaskInfo {
    TaskInfo {
        id: task(),
        title: Some("Hello".to_owned()),
        archived: false,
        pinned: None,
        project: Some(project()),
        folders: vec!["/home/ada/Bank".into()],
        access: AccessLevel::FullAccess,
        grants: vec![Grant::BrowserControl],
        approval_mode: ApprovalMode::Ask,
        model: Some("opus".to_owned()),
        thinking_level: Some(concierge_core::ThinkingLevel::High),
        status: TaskStatus::Failed {
            message: "claude exited".to_owned(),
        },
        created: 1,
        last_activity: 2,
        place: 7,
    }
}

#[test]
fn updates_survive_the_wire() {
    let info = failed_task_info();
    let entry = |sequence, kind| Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        at: 3,
        kind,
        subagent: None,
    };
    let updates = [
        Update::Entry {
            entry: entry(
                9,
                EntryKind::Message {
                    author: Author::Claude,
                    text: "Hi".to_owned(),
                    attachments: Vec::new(),
                    mentions: Vec::new(),
                },
            ),
        },
        Update::Entry {
            entry: entry(
                10,
                EntryKind::Output {
                    path: "/home/ada/report.md".into(),
                    change: OutputChange::Changed,
                    work_file: true,
                },
            ),
        },
        Update::Entry {
            entry: entry(
                11,
                EntryKind::Notice {
                    text: "MCP server notes did not start".to_owned(),
                    remedy: None,
                },
            ),
        },
        Update::Entry {
            entry: entry(
                12,
                EntryKind::CommandOutput {
                    command: Some("mcp".to_owned()),
                    text: "21 MCP server(s): 18 connected".to_owned(),
                },
            ),
        },
        Update::Entry {
            entry: entry(
                13,
                EntryKind::CommandOutput {
                    command: None,
                    text: "Usage: 12%".to_owned(),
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
        Update::TaskDeleted { task: task() },
        Update::ContextWindowChanged {
            context_window: Some(ContextWindowUsage {
                used: 714_800,
                window: 1_000_000,
            }),
        },
        Update::ContextWindowChanged {
            context_window: None,
        },
    ];
    for update in updates {
        round_trip(&ServerFrame::Update {
            subscription: RequestId(2),
            update,
        });
    }
}

#[test]
fn a_subagents_entries_and_which_subagents_run_survive_the_wire() {
    let call = Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 8,
        },
        at: 3,
        kind: EntryKind::ToolCall {
            call: "toolu_read".to_owned(),
            tool: "Read".to_owned(),
            input: r#"{"file_path":"/home/ada/a.txt"}"#.to_owned(),
        },
        subagent: Some("toolu_agent".to_owned()),
    };
    for update in [
        Update::Entry { entry: call },
        Update::SubagentsChanged {
            running: vec!["toolu_agent".to_owned(), "toolu_other".to_owned()],
        },
        Update::SubagentsChanged {
            running: Vec::new(),
        },
    ] {
        round_trip(&ServerFrame::Update {
            subscription: RequestId(2),
            update,
        });
    }
}

#[test]
fn an_entry_names_its_subagent_only_when_it_has_one() {
    let own = Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 1,
        },
        at: 1,
        kind: EntryKind::Created,
        subagent: None,
    };
    let subagents = Entry {
        subagent: Some("toolu_agent".to_owned()),
        ..own.clone()
    };

    assert!(round_trip(&own).get("subagent").is_none());
    assert_eq!(round_trip(&subagents)["subagent"], json!("toolu_agent"));
    let older: Entry = serde_json::from_value(json!({
        "id": {"machine": MACHINE, "sequence": 1},
        "at": 1,
        "kind": {"type": "created"}
    }))
    .unwrap();
    assert_eq!(older, own);
}

#[test]
fn a_tool_result_says_whether_it_was_refused_and_an_older_one_reads_as_not() {
    let refused = EntryKind::ToolResult {
        call: "toolu_write".to_owned(),
        output: "The user refused to let Claude use this tool.".to_owned(),
        failed: true,
        refused: true,
    };

    assert_eq!(round_trip(&refused)["refused"], json!(true));
    let older: EntryKind = serde_json::from_value(json!({
        "type": "tool_result",
        "call": "toolu_read",
        "output": "No such file",
        "failed": true
    }))
    .unwrap();
    assert_eq!(
        older,
        EntryKind::ToolResult {
            call: "toolu_read".to_owned(),
            output: "No such file".to_owned(),
            failed: true,
            refused: false,
        }
    );
}

#[test]
fn questions_their_answers_and_their_history_survive_the_wire() {
    for request in [
        Request::AnswerQuestion {
            task: task(),
            request: "q1".to_owned(),
            answer: QuestionAnswer::Answered {
                replies: vec![QuestionReply {
                    picked: vec!["Summary".to_owned()],
                    other: None,
                    notes: Some("keep it short".to_owned()),
                }],
            },
        },
        Request::AnswerQuestion {
            task: task(),
            request: "q2".to_owned(),
            answer: QuestionAnswer::Declined,
        },
    ] {
        round_trip(&ClientFrame {
            id: RequestId(4),
            request,
        });
    }
    let entry = Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 12,
        },
        at: 3,
        kind: EntryKind::Questions {
            call: Some("toolu_1".to_owned()),
            questions: vec![AnsweredQuestion {
                header: "Format".to_owned(),
                question: "How should I format it?".to_owned(),
                answer: Some("Summary, Both".to_owned()),
                notes: None,
            }],
            declined: false,
        },
        subagent: None,
    };
    let prompt = QuestionPrompt {
        request: "q1".to_owned(),
        questions: vec![Question {
            question: "How should I format it?".to_owned(),
            header: "Format".to_owned(),
            multi_select: true,
            options: vec![QuestionOption {
                label: "Summary (Recommended)".to_owned(),
                description: "Brief".to_owned(),
                preview: Some("```\n# Title\n```".to_owned()),
                recommended: true,
            }],
        }],
    };
    for update in [
        Update::Entry { entry },
        Update::QuestionAsked { prompt },
        Update::QuestionResolved {
            request: "q1".to_owned(),
            resolution: QuestionResolution::Declined,
        },
        Update::Status {
            status: TaskStatus::AwaitingAnswer,
        },
    ] {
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
fn the_claude_check_names_its_state() {
    let unknown = Response::Claude {
        check: Box::new(ClaudeCheck {
            status: ClaudeStatus::Unknown {
                message: "it timed out".to_owned(),
            },
            program: None,
            version: None,
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: None,
            sign_in: Some(SignInProgress::Waiting {
                method: SignInMethod::Subscription,
            }),
            restarting: false,
        }),
    };

    let json = round_trip(&unknown);

    assert_eq!(json["type"], json!("claude"));
    assert_eq!(
        json["check"]["status"],
        json!({"state": "unknown", "message": "it timed out"})
    );
    assert_eq!(
        json["check"]["sign_in"],
        json!({"state": "waiting", "method": "subscription"})
    );
}

#[test]
fn account_requests_survive_the_wire_and_write_a_machine_as_its_id() {
    for request in account_requests() {
        round_trip(&ClientFrame {
            id: RequestId(1),
            request,
        });
    }
    let [_, send, _, _, _, sign_out_machine] = account_requests();
    assert_eq!(
        serde_json::to_value(&send).unwrap(),
        json!({
            "type": "send_account_code",
            "server": "https://sync.example.com",
            "email": "ada@example.com",
        })
    );
    assert_eq!(
        serde_json::to_value(&sign_out_machine).unwrap(),
        json!({"type": "sign_out_machine", "machine": MACHINE})
    );
}

#[test]
fn every_account_status_survives_the_wire() {
    let statuses = [
        AccountStatus::SignedOut { notice: None },
        AccountStatus::SignedOut {
            notice: Some("This Machine was signed out.".to_owned()),
        },
        AccountStatus::CodeSent(PendingSignIn {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            new_account: true,
            expires_at: 1_760_000_600_000,
        }),
        AccountStatus::SignedIn(SignedInAccount {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            machines: vec![AccountMachine {
                id: MACHINE.parse().unwrap(),
                name: "workstation".to_owned(),
                this: true,
                signed_in: 1_760_000_000_000,
                last_seen: 1_760_000_500_000,
            }],
            problem: Some("Couldn't reach https://sync.example.com.".to_owned()),
        }),
    ];
    let states: Vec<Value> = statuses
        .into_iter()
        .map(|status| {
            let json = round_trip(&ServerFrame::Response {
                id: RequestId(4),
                outcome: Outcome::Ok(Response::Account {
                    status: Box::new(status),
                }),
            });
            json["outcome"]["ok"]["status"]["state"].clone()
        })
        .collect();
    assert_eq!(
        states,
        [
            json!("signed_out"),
            json!("signed_out"),
            json!("code_sent"),
            json!("signed_in")
        ]
    );
}

#[test]
fn an_account_status_from_an_older_daemon_reads_without_its_optional_parts() {
    let signed_out: AccountStatus = serde_json::from_value(json!({"state": "signed_out"})).unwrap();
    assert_eq!(signed_out, AccountStatus::SignedOut { notice: None });
    let signed_in: AccountStatus = serde_json::from_value(json!({
        "state": "signed_in",
        "server": "https://sync.example.com",
        "email": "ada@example.com",
    }))
    .unwrap();
    let AccountStatus::SignedIn(account) = signed_in else {
        panic!("{signed_in:?}");
    };
    assert_eq!(account.machines, []);
    assert_eq!(account.problem, None);
}

#[test]
fn signing_in_names_what_to_sign_in_to() {
    let frame = ClientFrame {
        id: RequestId(3),
        request: Request::SignInClaude {
            method: SignInMethod::Console,
        },
    };

    assert_eq!(
        serde_json::to_value(&frame).unwrap()["request"],
        json!({"type": "sign_in_claude", "method": "console"})
    );
}

#[test]
fn a_task_id_that_isnt_a_uuid_is_refused() {
    let result: Result<Request, _> =
        serde_json::from_value(json!({"type": "interrupt", "task": "not-a-uuid"}));

    assert!(result.is_err());
}

#[test]
fn a_context_window_change_carries_the_tokens_used_and_the_window() {
    let update = ServerFrame::Update {
        subscription: RequestId(2),
        update: Update::ContextWindowChanged {
            context_window: Some(ContextWindowUsage {
                used: 19_848,
                window: 200_000,
            }),
        },
    };

    assert_eq!(
        round_trip(&update),
        json!({
            "frame": "update",
            "subscription": 2,
            "update": {
                "type": "context_window_changed",
                "context_window": {"used": 19_848, "window": 200_000},
            },
        })
    );
}
