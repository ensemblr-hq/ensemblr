//! The wire shape of every frame, request, response and update.

mod approval;
mod projects;
mod requests;
mod sync;
mod updates;

use concierge_core::{AccessLevel, ApprovalMode, AutomationId, ProjectId, TaskId};
use serde_json::{Value, json};

use super::{ClientFrame, Failure, FailureKind, Outcome, RequestId, ServerFrame, Update};
use crate::automation::{AutomationSpec, TriggerSpec};
use crate::request::Request;
use crate::response::Response;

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
        read_only: Vec::new(),
        access: AccessLevel::FolderAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::TerminalCommand,
        machines: None,
    }
}

#[test]
fn a_task_created_without_a_project_or_folders_gets_neither() {
    let request: Request =
        serde_json::from_value(json!({"type": "create_task", "approval_mode": "ask"})).unwrap();

    assert_eq!(
        request,
        Request::CreateTask(crate::NewTask {
            access: None,
            approval_mode: Some(ApprovalMode::Ask),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            grants: None,
            harness: None,
            account: None,
        })
    );
}

#[test]
fn a_task_created_without_an_access_level_or_approval_mode_leaves_both_to_the_daemon() {
    let request: Request = serde_json::from_value(json!({"type": "create_task"})).unwrap();
    let unnamed = Request::CreateTask(crate::NewTask {
        access: None,
        approval_mode: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        grants: None,
        harness: None,
        account: None,
    });

    assert_eq!(request, unnamed);
    let json = round_trip(&unnamed);
    assert_eq!(json["access"], Value::Null);
    assert_eq!(json["approval_mode"], Value::Null);
}

#[test]
fn a_task_created_with_an_access_level_and_approval_mode_keeps_both() {
    let json = round_trip(&Request::CreateTask(crate::NewTask {
        access: Some(AccessLevel::HomeAccess),
        approval_mode: Some(ApprovalMode::Auto),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        grants: None,
        harness: None,
        account: None,
    }));

    assert_eq!(json["access"], json!("home_access"));
    assert_eq!(json["approval_mode"], json!("auto"));
}

#[test]
fn a_tasks_access_level_is_written_as_a_word() {
    let request = Request::CreateTask(crate::NewTask {
        access: Some(AccessLevel::FolderAccess),
        approval_mode: Some(ApprovalMode::Ask),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        grants: None,
        harness: None,
        account: None,
    });

    let json = round_trip(&request);

    assert_eq!(json["access"], json!("folder_access"));
}

#[test]
fn a_tasks_project_is_its_id_or_null() {
    let in_project = round_trip(&Request::CreateTask(crate::NewTask {
        access: Some(AccessLevel::FullAccess),
        approval_mode: Some(ApprovalMode::Auto),
        project: Some(project()),
        folders: Vec::new(),
        read_only: Vec::new(),
        grants: None,
        harness: None,
        account: None,
    }));
    let alone = round_trip(&Request::CreateTask(crate::NewTask {
        access: Some(AccessLevel::FullAccess),
        approval_mode: Some(ApprovalMode::Auto),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        grants: None,
        harness: None,
        account: None,
    }));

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
fn a_run_requested_from_another_machine_names_the_machines_asked() {
    let requested = Response::RunRequested {
        machines: vec!["desktop".to_owned(), "studio".to_owned()],
    };

    assert_eq!(
        round_trip(&requested),
        json!({"type": "run_requested", "machines": ["desktop", "studio"]})
    );
}
