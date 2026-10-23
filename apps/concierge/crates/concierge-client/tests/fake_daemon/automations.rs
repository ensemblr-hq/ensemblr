//! Automations: creating, running, listing runs, turning off and placing
//! them, and "Run now" from another Machine.

use super::{FakeDaemon, task_id, within};
use concierge_client::{
    AutomationInfo, AutomationSpec, Client, ClientError, RunCause, RunInfo, RunNow, RunState,
    TaskStatus, TriggerSpec,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId};
use concierge_protocol::{Request, Response};

const AUTOMATION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
const RUN: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";

fn spec() -> AutomationSpec {
    AutomationSpec {
        name: "Receipts".to_owned(),
        prompt: "Sort the new receipts".to_owned(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FolderAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::TerminalCommand,
        machines: None,
    }
}

fn automation_info() -> AutomationInfo {
    AutomationInfo {
        id: AUTOMATION.parse().unwrap(),
        slug: "receipts".to_owned(),
        spec: spec(),
        machine_names: vec!["desktop".to_owned()],
        runs_here: true,
        enabled: true,
        armed: true,
        problem: None,
        next_run: None,
        last_run: None,
        webhook: None,
        account: concierge_core::AccountChoice::ThisMachineOnly,
    }
}

fn run_info() -> RunInfo {
    RunInfo {
        id: RUN.parse().unwrap(),
        automation: AUTOMATION.parse().unwrap(),
        task: task_id(),
        cause: RunCause::RunNow,
        started: 7,
        title: None,
        task_deleted: false,
        status: TaskStatus::Working,
        outcome: None,
        state: RunState::Running,
    }
}

#[tokio::test]
async fn creating_an_automation_sends_the_spec_and_returns_the_automation() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::CreateAutomation {
                spec: spec(),
                connectors: None,
                account: None,
            }
        );
        peer.respond(
            frame.id,
            Response::Automation {
                automation: Box::new(automation_info()),
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.create_automation(spec()).await
    };

    let (_peer, created) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(created.unwrap(), automation_info());
}

#[tokio::test]
async fn run_now_and_the_terminal_trigger_are_different_requests() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        for expected in [
            Request::RunAutomationNow { automation },
            Request::TriggerAutomation { automation },
        ] {
            let frame = peer.request().await;
            assert_eq!(frame.request, expected);
            peer.respond(frame.id, Response::Run { run: run_info() })
                .await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let now = client.run_automation_now(automation).await;
        let triggered = client.trigger_automation(automation).await;
        (now, triggered)
    };

    let (_peer, (now, triggered)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(now.unwrap(), RunNow::Started(run_info()));
    assert_eq!(triggered.unwrap(), run_info());
}

#[tokio::test]
async fn an_automations_runs_come_back_as_the_daemon_lists_them() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::AutomationRuns {
                automation,
                limit: 5
            }
        );
        peer.respond(
            frame.id,
            Response::Runs {
                runs: vec![run_info()],
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.automation_runs(automation, 5).await
    };

    let (_peer, runs) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(runs.unwrap(), vec![run_info()]);
}

#[tokio::test]
async fn the_run_of_a_task_is_asked_for_by_task_and_may_be_none() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        for answer in [Some(run_info()), None] {
            let frame = peer.request().await;
            assert_eq!(frame.request, Request::RunOfTask { task: task_id() });
            peer.respond(frame.id, Response::RunOfTask { run: answer })
                .await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let first = client.run_of_task(task_id()).await;
        let second = client.run_of_task(task_id()).await;
        (first, second)
    };

    let (_peer, (first, second)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first.unwrap(), Some(run_info()));
    assert_eq!(second.unwrap(), None);
}

#[tokio::test]
async fn turning_an_automation_off_and_placing_it_send_their_own_requests() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let off = AutomationInfo {
        enabled: false,
        armed: false,
        ..automation_info()
    };
    let answered = off.clone();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::SetAutomationEnabled {
                automation,
                enabled: false
            }
        );
        peer.respond(
            frame.id,
            Response::Automation {
                automation: Box::new(answered),
            },
        )
        .await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::PlaceAutomation {
                automation,
                before: None
            }
        );
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let turned = client.set_automation_enabled(automation, false).await;
        let placed = client.place_automation(automation, None).await;
        (turned, placed)
    };

    let (_peer, (turned, placed)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(turned.unwrap(), off);
    placed.unwrap();
}

#[tokio::test]
async fn deleting_an_automation_against_the_wrong_kind_of_answer_is_unexpected() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::DeleteAutomation { automation });
        peer.respond(frame.id, Response::Runs { runs: Vec::new() })
            .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.delete_automation(automation).await
    };

    let (_peer, deleted) = within(async { tokio::join!(server, client) }).await;

    assert!(matches!(deleted, Err(ClientError::Unexpected)));
}

#[tokio::test]
async fn run_now_from_another_machine_says_which_machines_were_asked() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::RunAutomationNow { automation });
        let machines = vec!["desktop".to_owned(), "studio".to_owned()];
        peer.respond(frame.id, Response::RunRequested { machines })
            .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.run_automation_now(automation).await
    };

    let (_peer, now) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(
        now.unwrap(),
        RunNow::Requested {
            machines: vec!["desktop".to_owned(), "studio".to_owned()]
        }
    );
}
