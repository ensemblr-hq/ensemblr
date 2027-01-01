//! Requests on the wire, and the Account's requests and statuses.

use super::{ClientFrame, Failure, FailureKind, Outcome, RequestId, ServerFrame};
use super::{MACHINE, TASK, automation, project, round_trip, spec, task};
use crate::account::{AccountAlias, AccountEntry, AccountMachine, AccountsStatus, PendingSignIn};
use crate::automation::{RunCause, RunInfo, RunState};
use crate::claude::SignInMethod;
use crate::request::Request;
use crate::response::Response;
use crate::skill::SkillRequest;
use crate::task::{PermissionAnswer, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode};
use serde_json::json;
use std::path::PathBuf;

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
    reason = "one case for each request, which is the point of the test"
)]
fn every_request_survives_the_wire() {
    let requests = [
        Request::ListTasks { archived: true },
        Request::CreateTask(crate::NewTask {
            access: Some(AccessLevel::Sandboxed),
            approval_mode: Some(ApprovalMode::Ask),
            project: Some(project()),
            folders: vec!["/home/ada/Taxes".into()],
            read_only: Vec::new(),
            grants: None,
            harness: None,
            account: None,
        }),
        Request::AttachFolder {
            task: task(),
            path: "/home/ada/Taxes".into(),
            read_only: false,
        },
        Request::AttachFolder {
            task: task(),
            path: "/home/ada/Photos".into(),
            read_only: true,
        },
        Request::SetFolderMode {
            target: crate::FolderTarget::Task { id: task() },
            folder: "/home/ada/Taxes".into(),
            read_only: true,
        },
        Request::SetFolderMode {
            target: crate::FolderTarget::Project { id: project() },
            folder: "/home/ada/Receipts".into(),
            read_only: false,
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
            read_only: Vec::new(),
            account: None,
        },
        Request::RenameProject {
            project: project(),
            name: "Taxes 2026".to_owned(),
        },
        Request::AttachProjectFolder {
            project: project(),
            path: "/home/ada/Receipts".into(),
            read_only: false,
        },
        Request::DetachProjectFolder {
            project: project(),
            path: "/home/ada/Receipts".into(),
        },
        Request::OpenInstructions { project: project() },
        Request::PreviewInstructions { project: project() },
        Request::ProjectMemory { project: project() },
        Request::ReadMemoryFile {
            project: project(),
            name: "tone.md".to_owned(),
        },
        Request::WriteMemoryFile {
            project: project(),
            name: "tone.md".to_owned(),
            text: "Keep it short.".to_owned(),
        },
        Request::DeleteMemoryFile {
            project: project(),
            name: "tone.md".to_owned(),
        },
        Request::Skill(SkillRequest::List),
        Request::Skill(SkillRequest::Read {
            name: "weekly-report".to_owned(),
        }),
        Request::Skill(SkillRequest::Save {
            previous: Some("old-report".to_owned()),
            text: "---\nname: weekly-report\ndescription: d\n---\n".to_owned(),
            account: None,
        }),
        Request::Skill(SkillRequest::SetEnabled {
            name: "weekly-report".to_owned(),
            enabled: false,
        }),
        Request::Skill(SkillRequest::Delete {
            name: "weekly-report".to_owned(),
        }),
        Request::ProjectOutputs { project: project() },
        Request::SendMessage {
            task: task(),
            text: "hello".to_owned(),
            attachments: vec!["/home/ada/a.pdf".into()],
            without_unmapped: false,
        },
        Request::SetModel {
            task: task(),
            model: Some("opus".to_owned()),
        },
        Request::SetModel {
            task: task(),
            model: None,
        },
        Request::SetHarness {
            task: task(),
            harness: concierge_core::Harness::Codex,
        },
        Request::FindFiles {
            task: task(),
            query: "rec".to_owned(),
            limit: 20,
        },
        Request::Interrupt { task: task() },
        Request::StopSubagent {
            task: task(),
            call: "toolu_start".to_owned(),
        },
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
        Request::SubscribeTask {
            task: task(),
            showing: None,
        },
        Request::SubscribeTask {
            task: task(),
            showing: Some(TASK.parse().unwrap()),
        },
        Request::SubscribeTaskList,
        Request::Search {
            query: "invoice".to_owned(),
            limit: 20,
        },
        Request::CheckSetup,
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
fn account_requests() -> [Request; 9] {
    [
        Request::Accounts,
        Request::SendAccountCode {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
        },
        Request::SignInAccount {
            code: "012345".to_owned(),
        },
        Request::CancelAccountSignIn,
        Request::SignOutAccount {
            account: ACCOUNT.parse().unwrap(),
            force: false,
        },
        Request::SignOutAccount {
            account: ACCOUNT.parse().unwrap(),
            force: true,
        },
        Request::SignOutMachine {
            account: ACCOUNT.parse().unwrap(),
            machine: MACHINE.parse().unwrap(),
        },
        Request::SetAccountAlias(AccountAlias {
            account: ACCOUNT.parse().unwrap(),
            alias: Some("Work".to_owned()),
        }),
        Request::SetAccountAlias(AccountAlias {
            account: ACCOUNT.parse().unwrap(),
            alias: None,
        }),
    ]
}

/// The Account the Account requests name.
const ACCOUNT: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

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
            account: None,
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
fn account_requests_survive_the_wire_and_write_a_machine_as_its_id() {
    for request in account_requests() {
        round_trip(&ClientFrame {
            id: RequestId(1),
            request,
        });
    }
    let [
        _,
        send,
        _,
        _,
        sign_out,
        _,
        sign_out_machine,
        alias,
        no_alias,
    ] = account_requests();
    assert_eq!(
        serde_json::to_value(&alias).unwrap(),
        json!({"type": "set_account_alias", "account": ACCOUNT, "alias": "Work"})
    );
    assert_eq!(
        serde_json::to_value(&no_alias).unwrap(),
        json!({"type": "set_account_alias", "account": ACCOUNT, "alias": null})
    );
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
        json!({"type": "sign_out_machine", "account": ACCOUNT, "machine": MACHINE})
    );
    assert_eq!(
        serde_json::to_value(&sign_out).unwrap(),
        json!({"type": "sign_out_account", "account": ACCOUNT, "force": false})
    );
}

#[test]
fn the_accounts_survive_the_wire() {
    let status = AccountsStatus {
        accounts: vec![AccountEntry {
            account: ACCOUNT.parse().unwrap(),
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            alias: Some("Home".to_owned()),
            machines: vec![AccountMachine {
                id: MACHINE.parse().unwrap(),
                name: "workstation".to_owned(),
                this: true,
                signed_in: 1_760_000_000_000,
                last_seen: 1_760_000_500_000,
            }],
            problem: Some("Couldn't reach https://sync.example.com.".to_owned()),
            sync: None,
            signed_out_elsewhere: false,
        }],
        signing_in: Some(PendingSignIn {
            server: "https://work.example.com".to_owned(),
            email: "ada@work.example.com".to_owned(),
            new_account: true,
            expires_at: 1_760_000_600_000,
        }),
        notice: Some("This Machine was signed out.".to_owned()),
    };
    let json = round_trip(&ServerFrame::Response {
        id: RequestId(4),
        outcome: Outcome::Ok(Response::Accounts {
            status: Box::new(status),
        }),
    });
    assert_eq!(json["outcome"]["ok"]["type"], json!("accounts"));
    assert_eq!(
        json["outcome"]["ok"]["status"]["accounts"][0]["account"],
        json!(ACCOUNT)
    );
    round_trip(&AccountsStatus::default());
}

#[test]
fn signing_in_names_what_to_sign_in_to() {
    let frame = ClientFrame {
        id: RequestId(3),
        request: Request::FixHarness(crate::HarnessFix {
            harness: concierge_core::Harness::ClaudeCode,
            action: crate::FixAction::SignIn {
                method: SignInMethod::Console,
            },
        }),
    };

    assert_eq!(
        serde_json::to_value(&frame).unwrap()["request"],
        json!({
            "type": "fix_harness",
            "harness": "claude-code",
            "action": {"action": "sign_in", "method": "console"},
        })
    );
}

#[test]
fn a_task_id_that_isnt_a_uuid_is_refused() {
    let result: Result<Request, _> =
        serde_json::from_value(json!({"type": "interrupt", "task": "not-a-uuid"}));

    assert!(result.is_err());
}

#[test]
fn a_skill_request_is_written_beside_the_other_requests() {
    let request = Request::Skill(SkillRequest::SetEnabled {
        name: "weekly-report".to_owned(),
        enabled: true,
    });
    let written = json!({"type": "set_skill_enabled", "name": "weekly-report", "enabled": true});

    assert_eq!(serde_json::to_value(&request).unwrap(), written);
    assert_eq!(serde_json::from_value::<Request>(written).unwrap(), request);
    assert_eq!(
        serde_json::to_value(Request::Skill(SkillRequest::List)).unwrap(),
        json!({"type": "list_skills"})
    );
}
