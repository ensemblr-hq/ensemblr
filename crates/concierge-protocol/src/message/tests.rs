//! The wire shape of every frame, request, response and update.

mod requests;
mod sync;
mod updates;

use concierge_core::{AccessLevel, ApprovalMode, AutomationId, OutputChange, ProjectId, TaskId};
use serde_json::{Value, json};

use super::{ClientFrame, Failure, FailureKind, Outcome, RequestId, ServerFrame, Update};
use crate::automation::{AutomationSpec, TriggerSpec};
use crate::project::{OutputInfo, ProjectInfo, TaskDirectories};
use crate::request::Request;
use crate::response::Response;
use crate::task::EntryKind;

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
fn a_run_requested_from_another_machine_names_the_home_machine() {
    let requested = Response::RunRequested {
        home: "desktop".to_owned(),
    };

    assert_eq!(
        round_trip(&requested),
        json!({"type": "run_requested", "home": "desktop"})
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
                places: Vec::new(),
                conflicts: Vec::new(),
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
            elsewhere: None,
        }],
    });
    assert_eq!(outputs["outputs"][0]["change"], json!("created"));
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
