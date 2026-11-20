//! Automations and Runs driven through `concierge-client`, with the fake
//! `claude` from phase 2.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use concierge_client::{
    AutomationInfo, AutomationSpec, Client, ClientError, FailureKind, PermissionAnswer, RunCause,
    RunInfo, RunOutcome, RunState, TaskStatus, TriggerSpec, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId, Grant};
use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{Hello, HelloReply};
use concierge_protocol::{ClientFrame, PROTOCOL_VERSION, Request, RequestId};
use support::{HANDSHAKE, Harness, PATIENCE, REPLY, eventually, turn_finished, updates_until};
use tokio::net::UnixStream;
use tokio::time::{sleep, timeout};

/// Reads the message, asks to write a file, reads the answer and ends the
/// turn.
const ASKS_TO_WRITE: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","display_name":"Write","input":{"file_path":"/home/user/note.txt","content":"hi"},"description":"note.txt","tool_use_id":"call-1"}}
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Reads the message and starts answering, then ends the turn when
/// interrupted.
const INTERRUPTIBLE: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"parent_tool_use_id":null}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// Reads the message and dies with "boom".
const CRASHES: &str = "<\nstderr boom\nexit 3\n";

const PROMPT: &str = "Sort the new receipts";

fn spec(name: &str, trigger: TriggerSpec) -> AutomationSpec {
    AutomationSpec {
        name: name.to_owned(),
        prompt: PROMPT.to_owned(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger,
        machines: None,
    }
}

fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

fn message_of(error: &ClientError) -> String {
    match error {
        ClientError::Daemon(failure) => failure.message.clone(),
        other => panic!("expected the daemon to refuse, got {other:?}"),
    }
}

/// The Run `run` as the Automation's history lists it, once it has an
/// outcome.
async fn ended(client: &Client, automation: AutomationId, run: &RunInfo) -> RunOutcome {
    timeout(PATIENCE, async {
        loop {
            let runs = client.automation_runs(automation, 20).await.unwrap();
            if let Some(outcome) = runs
                .iter()
                .find(|listed| listed.id == run.id)
                .and_then(|listed| listed.outcome)
            {
                return outcome;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the Run to end in time"))
}

async fn finish_turn(client: &Client, run: &RunInfo) {
    let (_, mut subscription) = client.attach(run.task).await.unwrap();
    if subscription.state().task.status == TaskStatus::Working {
        updates_until(&mut subscription, turn_finished).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_survives_editing_and_a_daemon_restart_until_it_is_deleted() {
    let mut harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let made = client
        .create_automation(spec(
            "Receipts",
            TriggerSpec::Schedule {
                cron: "0 9 * * MON".to_owned(),
            },
        ))
        .await
        .unwrap();
    let edited = AutomationSpec {
        prompt: "Sort and total the receipts".to_owned(),
        ..made.spec.clone()
    };
    client.update_automation(made.id, edited).await.unwrap();
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let listed = client.list_automations().await.unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, made.id);
    assert_eq!(listed[0].spec.prompt, "Sort and total the receipts");
    assert_eq!(listed[0].spec.name, "Receipts");
    assert_eq!(listed[0].spec.machines, made.spec.machines);
    assert!(listed[0].runs_here);
    assert!(listed[0].next_run.is_some());
    client.delete_automation(made.id).await.unwrap();
    assert_eq!(client.list_automations().await.unwrap(), []);
    let error = client.delete_automation(made.id).await.unwrap_err();
    assert!(
        refused_as(&error, FailureKind::UnknownAutomation),
        "{error:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_off_and_the_users_order_survive_an_edit_and_a_daemon_restart() {
    let mut harness = Harness::start("");
    let client = harness.client().await;
    let receipts = client
        .create_automation(spec("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    let digest = client
        .create_automation(spec("Digest", TriggerSpec::TerminalCommand))
        .await
        .unwrap();
    client
        .place_automation(receipts.id, Some(digest.id))
        .await
        .unwrap();

    let off = client
        .set_automation_enabled(receipts.id, false)
        .await
        .unwrap();
    // A rename, as the sidebar sends it: the spec it shows, one field
    // changed.
    let renamed = AutomationSpec {
        name: "Zebra receipts".to_owned(),
        ..off.spec.clone()
    };
    let edited = client
        .update_automation(receipts.id, renamed)
        .await
        .unwrap();
    drop(client);
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let listed = client.list_automations().await.unwrap();

    assert!(!off.enabled);
    assert!(!off.armed);
    assert!(!edited.enabled);
    let order: Vec<AutomationId> = listed.iter().map(|automation| automation.id).collect();
    assert_eq!(order, [receipts.id, digest.id]);
    assert_eq!(listed[0].spec.name, "Zebra receipts");
    assert!(!listed[0].enabled);
    assert!(listed[1].enabled);
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_an_automation_to_what_it_already_is_changes_nothing() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let made = client
        .create_automation(spec("Digest", TriggerSpec::TerminalCommand))
        .await
        .unwrap();

    let again = client.set_automation_enabled(made.id, true).await.unwrap();
    let off = client.set_automation_enabled(made.id, false).await.unwrap();
    let still_off = client.set_automation_enabled(made.id, false).await.unwrap();

    assert!(made.enabled);
    assert_eq!(again, made);
    assert!(!off.enabled);
    assert_eq!(still_off, off);
    let unknown = "0190f0e2-6c1e-7b1a-9f00-00000000beef".parse().unwrap();
    let refused = client
        .set_automation_enabled(unknown, false)
        .await
        .unwrap_err();
    assert!(
        refused_as(&refused, FailureKind::UnknownAutomation),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn automations_with_one_name_get_numbered_slugs_that_stay_put() {
    let mut harness = Harness::start("");
    let client = harness.client().await;
    let first = client
        .create_automation(spec("Receipts", TriggerSpec::TerminalCommand))
        .await
        .unwrap();
    let second = client
        .create_automation(spec("receipts!", TriggerSpec::LocalWebhook))
        .await
        .unwrap();

    let edited = client
        .update_automation(
            second.id,
            AutomationSpec {
                prompt: "Sort them again".to_owned(),
                ..second.spec.clone()
            },
        )
        .await
        .unwrap();
    let rotated = client.rotate_webhook_secret(second.id).await.unwrap();
    client.delete_automation(first.id).await.unwrap();
    // With the first gone, a command naming the second still starts it.
    let saved_again = client
        .update_automation(second.id, second.spec.clone())
        .await
        .unwrap();
    let renamed = client
        .update_automation(
            second.id,
            AutomationSpec {
                name: "Taxes".to_owned(),
                ..second.spec.clone()
            },
        )
        .await
        .unwrap();
    drop(client);
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let listed = client.list_automations().await.unwrap();

    assert_eq!(first.slug, "receipts");
    assert_eq!(second.slug, "receipts-2");
    assert_eq!(edited.slug, "receipts-2");
    assert_eq!(rotated.slug, "receipts-2");
    assert_eq!(saved_again.slug, "receipts-2");
    assert_eq!(renamed.slug, "taxes");
    let slugs: Vec<&str> = listed.iter().map(|listed| listed.slug.as_str()).collect();
    assert_eq!(slugs, ["taxes"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn automations_keep_the_order_they_are_given() {
    let harness = Harness::start("");
    let client = harness.client().await;
    let mut made = Vec::new();
    for name in ["Gamma", "alpha", "Beta"] {
        made.push(
            client
                .create_automation(spec(name, TriggerSpec::TerminalCommand))
                .await
                .unwrap()
                .id,
        );
    }
    let [gamma, alpha, beta] = made[..] else {
        unreachable!("three Automations were made")
    };
    let order = async || {
        client
            .list_automations()
            .await
            .unwrap()
            .into_iter()
            .map(|automation| automation.id)
            .collect::<Vec<_>>()
    };
    // Never placed: by name.
    assert_eq!(order().await, [alpha, beta, gamma]);

    client.place_automation(gamma, Some(alpha)).await.unwrap();
    assert_eq!(order().await, [gamma, alpha, beta]);
    client.place_automation(gamma, None).await.unwrap();
    assert_eq!(order().await, [alpha, beta, gamma]);
    client.place_automation(beta, Some(alpha)).await.unwrap();
    assert_eq!(order().await, [beta, alpha, gamma]);

    // A new Automation comes after the ones the user placed.
    let delta = client
        .create_automation(spec("Delta", TriggerSpec::TerminalCommand))
        .await
        .unwrap()
        .id;
    assert_eq!(order().await, [beta, alpha, gamma, delta]);
    client.place_automation(delta, Some(beta)).await.unwrap();
    assert_eq!(order().await, [delta, beta, alpha, gamma]);

    let unknown = "0190f0e2-6c1e-7b1a-9f00-00000000beef".parse().unwrap();
    let refused = client.place_automation(unknown, None).await.unwrap_err();
    assert!(
        refused_as(&refused, FailureKind::UnknownAutomation),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn run_now_starts_a_run_whose_task_gets_the_prompt() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    finish_turn(&client, &run).await;

    assert_eq!(run.cause, RunCause::RunNow);
    assert_eq!(run.automation, automation.id);
    let (history, _) = client.attach(run.task).await.unwrap();
    assert!(
        history
            .iter()
            .any(|entry| format!("{entry:?}").contains(PROMPT)),
        "{history:?}"
    );
    let message_sent = harness
        .stdin()
        .iter()
        .any(|line| line["type"] == "user" && line.to_string().contains(PROMPT));
    assert!(message_sent, "{:?}", harness.stdin());
    assert_eq!(
        ended(&client, automation.id, &run).await,
        RunOutcome::Completed
    );
    let listed = client.list_automations().await.unwrap();
    assert!(listed[0].last_run.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_now_whose_client_hangs_up_at_once_still_gets_its_prompt() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();

    // Asks and hangs up without waiting: the daemon reads the request and
    // then the end of the stream, which drops the requests still waiting,
    // before the Run has started.
    let mut stream = UnixStream::connect(harness.socket()).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "a client that hangs up".to_owned(),
    };
    write_message(&mut stream, &hello).await.unwrap();
    let reply: Option<HelloReply> = read_message(&mut stream).await.unwrap();
    assert!(
        matches!(reply, Some(HelloReply::Welcome { .. })),
        "{reply:?}"
    );
    let frame = ClientFrame {
        id: RequestId(1),
        request: Request::RunAutomationNow {
            automation: automation.id,
        },
    };
    write_message(&mut stream, &frame).await.unwrap();
    drop(stream);

    eventually(|| {
        harness
            .stdin()
            .iter()
            .any(|line| line["type"] == "user" && line.to_string().contains(PROMPT))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_shows_up_as_a_task_with_the_prompt_as_its_title() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::TerminalCommand))
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    ended(&client, automation.id, &run).await;

    let runs = client.automation_runs(automation.id, 20).await.unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].title.as_deref(), Some(PROMPT));
    assert_eq!(runs[0].status, TaskStatus::Idle);
    let tasks = client.list_tasks(false).await.unwrap();
    assert_eq!(tasks[0].id, run.task);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_terminal_command_starts_only_an_automation_that_asks_for_it() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let scheduled = client
        .create_automation(spec(
            "Receipts",
            TriggerSpec::Schedule {
                cron: "0 9 * * MON".to_owned(),
            },
        ))
        .await
        .unwrap();
    let typed = client
        .create_automation(spec("Digest", TriggerSpec::TerminalCommand))
        .await
        .unwrap();

    let refused = client.trigger_automation(scheduled.id).await.unwrap_err();
    let run = client.trigger_automation(typed.id).await.unwrap();

    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused:?}"
    );
    let message = message_of(&refused);
    assert!(message.contains("a schedule"), "{message}");
    assert!(message.contains("run-now"), "{message}");
    assert_eq!(client.automation_runs(scheduled.id, 20).await.unwrap(), []);
    assert_eq!(run.cause, RunCause::TerminalCommand);
    ended(&client, typed.id, &run).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_terminal_command_starts_nothing_while_the_automation_is_turned_off() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let typed = client
        .create_automation(spec("Digest", TriggerSpec::TerminalCommand))
        .await
        .unwrap();
    client
        .set_automation_enabled(typed.id, false)
        .await
        .unwrap();

    let refused = client.trigger_automation(typed.id).await.unwrap_err();

    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused:?}"
    );
    let message = message_of(&refused);
    assert!(message.contains("is disabled"), "{message}");
    assert_eq!(client.automation_runs(typed.id, 20).await.unwrap(), []);
    client.set_automation_enabled(typed.id, true).await.unwrap();
    let run = client.trigger_automation(typed.id).await.unwrap();
    ended(&client, typed.id, &run).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn run_now_starts_an_automation_that_is_turned_off() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::TerminalCommand))
        .await
        .unwrap();
    client
        .set_automation_enabled(automation.id, false)
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

    assert_eq!(run.cause, RunCause::RunNow);
    assert_eq!(
        ended(&client, automation.id, &run).await,
        RunOutcome::Completed
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn run_now_starts_whatever_the_trigger_is_even_while_the_last_run_works() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let mut asking = spec("Notes", TriggerSpec::TerminalCommand);
    asking.approval_mode = ApprovalMode::Ask;
    let automation = client.create_automation(asking).await.unwrap();

    let first = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    let second = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    let third = client.trigger_automation(automation.id).await.unwrap();

    assert_ne!(first.task, second.task);
    assert_ne!(second.task, third.task);
    assert_eq!(
        client
            .automation_runs(automation.id, 20)
            .await
            .unwrap()
            .len(),
        3
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_in_ask_mode_waits_for_approval_and_raises_one_notification() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let mut asking = spec("Notes", TriggerSpec::LoginOrWake);
    asking.approval_mode = ApprovalMode::Ask;
    let automation = client.create_automation(asking).await.unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    eventually(|| !harness.notices.notices().is_empty()).await;

    let notices = harness.notices.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].task, run.task);
    assert_eq!(notices[0].action, "Write: note.txt");
    let runs = client.automation_runs(automation.id, 20).await.unwrap();
    assert_eq!(runs[0].status, TaskStatus::AwaitingApproval);
    assert_eq!(runs[0].outcome, None);
    let (_, mut subscription) = client.attach(run.task).await.unwrap();
    client
        .answer_permission(run.task, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        ended(&client, automation.id, &run).await,
        RunOutcome::Completed
    );
    assert_eq!(harness.notices.notices().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_claude_crashes_ends_as_failed() {
    let harness = Harness::start(&format!("{HANDSHAKE}{CRASHES}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

    assert_eq!(
        ended(&client, automation.id, &run).await,
        RunOutcome::Failed
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_cannot_start_shows_as_a_failed_task_instead_of_being_refused() {
    // The harness has no sandbox, so Folder access can't start.
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let mut sandboxed = spec("Receipts", TriggerSpec::LoginOrWake);
    sandboxed.access = AccessLevel::FolderAccess;
    let automation = client.create_automation(sandboxed).await.unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

    assert_eq!(
        ended(&client, automation.id, &run).await,
        RunOutcome::Failed
    );
    let runs = client.automation_runs(automation.id, 20).await.unwrap();
    assert!(
        matches!(runs[0].status, TaskStatus::Failed { .. }),
        "{runs:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_the_user_interrupts_ends_as_interrupted() {
    let harness = Harness::start(&format!("{HANDSHAKE}{INTERRUPTIBLE}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Count", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    let (_, mut subscription) = client.attach(run.task).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;

    client.interrupt(run.task).await.unwrap();

    assert_eq!(
        ended(&client, automation.id, &run).await,
        RunOutcome::Interrupted
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_at_work_when_the_daemon_stops_is_interrupted_after_the_restart() {
    let mut harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let mut asking = spec("Notes", TriggerSpec::LoginOrWake);
    asking.approval_mode = ApprovalMode::Ask;
    let automation = client.create_automation(asking).await.unwrap();
    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    eventually(|| !harness.notices.notices().is_empty()).await;
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;

    assert_eq!(
        ended(&client, automation.id, &run).await,
        RunOutcome::Interrupted
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_an_automation_keeps_its_runs_and_stops_new_ones() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    ended(&client, automation.id, &run).await;

    client.delete_automation(automation.id).await.unwrap();

    let runs = client.automation_runs(automation.id, 20).await.unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].outcome, Some(RunOutcome::Completed));
    let error = client.run_automation_now(automation.id).await.unwrap_err();
    assert!(
        refused_as(&error, FailureKind::UnknownAutomation),
        "{error:?}"
    );
    assert_eq!(client.list_tasks(false).await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_a_runs_task_keeps_the_run_in_history_marked_as_deleted() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    ended(&client, automation.id, &run).await;
    let before = client.run_of_task(run.task).await.unwrap().unwrap();

    client.delete_task(run.task).await.unwrap();

    assert_eq!(before.id, run.id);
    assert!(!before.task_deleted);
    assert_eq!(before.title.as_deref(), Some(PROMPT));
    let runs = client.automation_runs(automation.id, 20).await.unwrap();
    assert_eq!(runs.len(), 1);
    assert!(runs[0].task_deleted);
    assert_eq!(runs[0].title, None);
    assert_eq!(runs[0].outcome, Some(RunOutcome::Completed));
    assert_eq!(runs[0].state, RunState::Completed);
    let after = client.run_of_task(run.task).await.unwrap().unwrap();
    assert!(after.task_deleted);
    let error = client.attach(run.task).await.unwrap_err();
    assert!(refused_as(&error, FailureKind::UnknownTask), "{error:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_the_task_of_a_run_still_at_work_interrupts_the_run() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let mut asking = spec("Notes", TriggerSpec::TerminalCommand);
    asking.approval_mode = ApprovalMode::Ask;
    let automation = client.create_automation(asking).await.unwrap();
    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

    client.delete_task(run.task).await.unwrap();

    let runs = client.automation_runs(automation.id, 20).await.unwrap();
    assert!(runs[0].task_deleted);
    assert_eq!(runs[0].outcome, Some(RunOutcome::Interrupted));
    assert_eq!(runs[0].state, RunState::Interrupted);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_no_automation_started_has_no_run() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(client.run_of_task(task.id).await.unwrap(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grant_below_its_access_level_is_refused_with_the_reason() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let mut low = spec("Browse", TriggerSpec::LoginOrWake);
    low.access = AccessLevel::Sandboxed;
    low.grants = vec![Grant::BrowserControl];

    let error = client.create_automation(low).await.unwrap_err();

    assert!(
        refused_as(&error, FailureKind::GrantNeedsHigherAccess),
        "{error:?}"
    );
    assert!(message_of(&error).contains("Folder access"), "{error:?}");
    let mut high = spec("Browse", TriggerSpec::LoginOrWake);
    high.grants = vec![Grant::BrowserControl];
    let made = client.create_automation(high).await.unwrap();
    assert_eq!(made.spec.grants, [Grant::BrowserControl]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_that_is_not_a_cron_expression_is_refused() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;

    for cron in ["every morning", "", "99 * * * *"] {
        let error = client
            .create_automation(spec(
                "Receipts",
                TriggerSpec::Schedule {
                    cron: cron.to_owned(),
                },
            ))
            .await
            .unwrap_err();
        assert!(
            refused_as(&error, FailureKind::InvalidRequest),
            "{cron:?}: {error:?}"
        );
    }
    assert_eq!(client.list_automations().await.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_blank_name_a_blank_prompt_and_an_unknown_project_are_refused() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let nameless = spec(" ", TriggerSpec::LoginOrWake);
    let mut promptless = spec("Receipts", TriggerSpec::LoginOrWake);
    promptless.prompt = "  ".to_owned();
    let mut lost = spec("Receipts", TriggerSpec::LoginOrWake);
    lost.project = Some("0190f0e2-6c1e-7b1a-9f00-0000000000bb".parse().unwrap());

    let errors = [
        client.create_automation(nameless).await.unwrap_err(),
        client.create_automation(promptless).await.unwrap_err(),
        client.create_automation(lost).await.unwrap_err(),
    ];

    assert!(
        refused_as(&errors[0], FailureKind::InvalidRequest),
        "{errors:?}"
    );
    assert!(
        refused_as(&errors[1], FailureKind::InvalidRequest),
        "{errors:?}"
    );
    assert!(
        refused_as(&errors[2], FailureKind::UnknownProject),
        "{errors:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn folders_and_a_watched_folder_must_be_directories_that_exist() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let inbox = harness.folder("Inbox");
    let mut watching = spec(
        "Inbox",
        TriggerSpec::WatchedFolder {
            path: inbox.clone(),
        },
    );
    watching.folders = vec![inbox.clone()];

    let made = client.create_automation(watching).await.unwrap();
    let mut missing = spec("Gone", TriggerSpec::LoginOrWake);
    missing.folders = vec![inbox.join("nowhere")];
    let error = client.create_automation(missing).await.unwrap_err();
    let relative = spec(
        "Relative",
        TriggerSpec::WatchedFolder {
            path: "inbox".into(),
        },
    );
    let relative_error = client.create_automation(relative).await.unwrap_err();

    assert_eq!(made.spec.folders, vec![inbox.clone()]);
    assert_eq!(
        made.spec.trigger,
        TriggerSpec::WatchedFolder { path: inbox }
    );
    assert!(refused_as(&error, FailureKind::InvalidRequest), "{error:?}");
    assert!(
        refused_as(&relative_error, FailureKind::InvalidRequest),
        "{relative_error:?}"
    );
}

fn secret_of(info: &AutomationInfo) -> String {
    info.webhook.as_ref().unwrap().secret.clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhook_gets_a_url_and_a_secret_that_only_rotating_or_changing_the_trigger_replaces() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;

    let made = client
        .create_automation(spec("Hook", TriggerSpec::LocalWebhook))
        .await
        .unwrap();
    let webhook = made.webhook.clone().unwrap();
    let renamed = client
        .update_automation(
            made.id,
            AutomationSpec {
                name: "Hook 2".to_owned(),
                ..made.spec.clone()
            },
        )
        .await
        .unwrap();
    let rotated = client.rotate_webhook_secret(made.id).await.unwrap();
    let terminal = client
        .update_automation(
            made.id,
            AutomationSpec {
                trigger: TriggerSpec::TerminalCommand,
                ..made.spec.clone()
            },
        )
        .await
        .unwrap();
    let again = client
        .update_automation(
            made.id,
            AutomationSpec {
                trigger: TriggerSpec::LocalWebhook,
                ..made.spec.clone()
            },
        )
        .await
        .unwrap();

    assert_eq!(
        webhook.url,
        format!("http://127.0.0.1:47831/hooks/{}", made.id)
    );
    assert_eq!(webhook.secret.len(), 64);
    assert!(webhook.secret.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(secret_of(&renamed), webhook.secret);
    assert_ne!(secret_of(&rotated), webhook.secret);
    assert_eq!(terminal.webhook, None);
    assert_ne!(secret_of(&again), secret_of(&rotated));
    let plain = client
        .create_automation(spec("Plain", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    let refused = client.rotate_webhook_secret(plain.id).await.unwrap_err();
    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn runs_are_listed_newest_first_and_up_to_the_limit() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    let mut started = Vec::new();
    for _ in 0..3 {
        let run = client
            .run_automation_now(automation.id)
            .await
            .unwrap()
            .started()
            .unwrap();
        ended(&client, automation.id, &run).await;
        started.push(run.id);
        sleep(Duration::from_millis(5)).await;
    }

    let listed = client.automation_runs(automation.id, 2).await.unwrap();

    started.reverse();
    let ids: Vec<_> = listed.iter().map(|run| run.id).collect();
    assert_eq!(ids, started[..2]);
}
