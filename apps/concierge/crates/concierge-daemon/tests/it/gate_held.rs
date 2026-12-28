//! A call the hook holds for the user is never left hanging: a Stop, a
//! withdrawal, the end of its `claude`, a shutdown and the longest wait
//! each end it (ADR 0299).

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::time::Duration;

use concierge_client::{
    Client, ClientError, FailureKind, PermissionAnswer, PermissionPrompt, Resolution, TaskStatus,
    TaskSubscription, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use serde_json::json;

use crate::approval::{
    INIT, RESULT, asked, subagent_ended, subagent_launched, subagent_starts, until_asked,
};
use crate::gate::{bash, chat, hook, hook_line, hook_request, hooked, turn};
use crate::support::{Fake, HANDSHAKE, Harness, the_answer_to, turn_finished, updates_until};

/// Claude Code answers the control request it just read.
const ACKNOWLEDGED: &str = r#"> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Claude Code's result of an interrupted turn.
const INTERRUPTED: &str = r#"> {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"{{session_id}}"}
"#;

/// Why the hook `hook-{n}` was refused.
fn reason(harness: &Harness, n: usize) -> String {
    the_answer_to(harness, &format!("hook-{n}"))["response"]["response"]["hookSpecificOutput"]
        ["permissionDecisionReason"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Whether `update` says the card of `request` ended as `resolution`.
fn ended(update: &Update, request: &str, resolution: Resolution) -> bool {
    matches!(
        update,
        Update::PermissionResolved { request: ended, resolution: how }
            if ended == request && *how == resolution
    )
}

/// A Chat at Full access in Ask whose next message plays `scenario`, and
/// that waits on the card of `hook-1`.
async fn held(harness: &Harness, scenario: &str) -> (Client, TaskId, TaskSubscription) {
    let (client, task, mut subscription) = chat(
        harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        scenario,
    )
    .await;
    until_asked(&mut subscription, "hook-1").await;
    (client, task, subscription)
}

/// Waits until the fake `claude` of `harness` got an answer to `request`.
async fn answered(harness: &Harness, request: &str) {
    crate::support::eventually(|| {
        harness
            .stdin()
            .iter()
            .any(|line| line["response"]["request_id"] == request)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_refuses_a_held_call_and_one_that_comes_after_it() {
    let ls = bash("ls");
    let scenario = format!(
        "<\n{INIT}\n{}<\n{ACKNOWLEDGED}<\n{}{INTERRUPTED}",
        hook_line(1, "Bash", &ls),
        hook(2, "Bash", &ls),
    );
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = held(&harness, &scenario).await;

    client.interrupt(task).await.unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert!(
        updates
            .iter()
            .any(|update| ended(update, "hook-1", Resolution::Withdrawn))
    );
    for n in [1, 2] {
        assert_eq!(hooked(&harness, n), "deny");
        assert!(reason(&harness, n).contains("stopped this turn"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_refuses_the_held_calls_of_subagents_that_run_after_the_turn() {
    let ls = bash("ls");
    let from_subagent = |n: usize| {
        let mut request = hook_request(n, "Bash", &ls);
        request["request"]["input"]["agent_id"] = "a1".into();
        format!("> {request}\n")
    };
    let scenario = format!(
        "<\n{INIT}\n{}{}{RESULT}\n{}<\n<\n{ACKNOWLEDGED}{}<\n{}",
        subagent_starts("toolu_a", "a1"),
        subagent_launched("toolu_a", "a1"),
        from_subagent(1),
        from_subagent(2),
        subagent_ended("toolu_a", "a1"),
    );
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = held(&harness, &scenario).await;

    client.interrupt(task).await.unwrap();
    let updates = updates_until(&mut subscription, |update| {
        ended(update, "hook-1", Resolution::Withdrawn)
    })
    .await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    answered(&harness, "hook-2").await;
    for n in [1, 2] {
        assert_eq!(hooked(&harness, n), "deny");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_held_call_claude_code_cancels_is_withdrawn_without_an_answer() {
    let cancel = r#"> {"type":"control_cancel_request","request_id":"hook-1"}
"#;
    let scenario = turn(&[hook_line(1, "Bash", &bash("ls")), cancel.to_owned()]);
    let harness = Harness::start(HANDSHAKE);
    let (_client, _task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &scenario,
    )
    .await;

    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(
        updates
            .iter()
            .any(|update| ended(update, "hook-1", Resolution::Withdrawn))
    );
    assert!(
        harness
            .stdin()
            .iter()
            .all(|line| line["response"]["request_id"] != "hook-1")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_that_ends_refuses_what_it_still_holds() {
    let scenario = turn(&[hook_line(1, "Bash", &bash("ls"))]);
    let harness = Harness::start(HANDSHAKE);
    let (_client, _task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &scenario,
    )
    .await;

    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(
        updates
            .iter()
            .any(|update| ended(update, "hook-1", Resolution::Withdrawn))
    );
    answered(&harness, "hook-1").await;
    assert_eq!(hooked(&harness, 1), "deny");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_that_exits_takes_its_held_call_with_it() {
    let gate = crate::support::Gate::new();
    let scenario = format!(
        "<\n{INIT}\n{}{}exit 1\n",
        hook_line(1, "Bash", &bash("ls")),
        gate.wait(),
    );
    let harness = Harness::start(HANDSHAKE);
    let (_client, _task, mut subscription) = held(&harness, &scenario).await;

    gate.open();

    updates_until(&mut subscription, |update| {
        ended(update, "hook-1", Resolution::Withdrawn)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_that_stops_refuses_its_held_calls_first() {
    let scenario = format!(
        "<\n{INIT}\n{}<\n{ACKNOWLEDGED}<\n{INTERRUPTED}",
        hook_line(1, "Bash", &bash("ls")),
    );
    let mut harness = Harness::start(HANDSHAKE);
    let (_client, task, _subscription) = held(&harness, &scenario).await;

    harness.stop().await;

    assert_eq!(hooked(&harness, 1), "deny");
    harness.restart();
    let tasks = harness.client().await.list_tasks(false).await.unwrap();
    let task = tasks.iter().find(|info| info.id == task).unwrap();
    assert_eq!(task.status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_nobody_answers_in_time_is_refused_and_its_card_goes() {
    let scenario = format!("{HANDSHAKE}{}", turn(&[hook(1, "Bash", &bash("ls"))]));
    let harness = Harness::with(&Fake {
        scenario: &scenario,
        gate_hold: Some(Duration::from_millis(500)),
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap().id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "go", Vec::new()).await.unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates).len(), 1);
    assert!(
        updates
            .iter()
            .any(|update| ended(update, "hook-1", Resolution::Denied))
    );
    assert_eq!(hooked(&harness, 1), "deny");
    assert!(reason(&harness, 1).contains("in time"));
    let late = client
        .answer_permission(task, "hook-1", PermissionAnswer::Allow)
        .await;
    assert!(
        matches!(
            &late,
            Err(ClientError::Daemon(failure))
                if failure.kind == FailureKind::UnknownPermissionRequest
        ),
        "{late:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hook_without_a_call_id_is_refused() {
    let request = json!({
        "type": "control_request",
        "request_id": "hook-1",
        "request": {
            "subtype": "hook_callback",
            "callback_id": "ensemblr-gate",
            "input": {"tool_name": "Bash", "tool_input": {"command": "ls"}},
        },
    });
    let harness = Harness::start(HANDSHAKE);
    let (_client, _task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &turn(&[format!("> {request}\n<\n")]),
    )
    .await;

    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert_eq!(hooked(&harness, 1), "deny");
}

/// The hook's run for call `n`, `ls`, made by the Subagent `a1`.
fn from_a1(n: usize) -> String {
    let mut request = hook_request(n, "Bash", &bash("ls"));
    request["request"]["input"]["agent_id"] = "a1".into();
    format!("> {request}\n")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_that_ended_leaves_no_allowance_behind() {
    let asks_again = json!({
        "type": "control_request",
        "request_id": "perm-1",
        "request": {
            "subtype": "can_use_tool",
            "tool_name": "Bash",
            "input": bash("ls"),
            "tool_use_id": "call-1",
            "agent_id": "a1",
        },
    });
    let scenario = turn(&[
        subagent_starts("toolu_a", "a1"),
        subagent_launched("toolu_a", "a1"),
        from_a1(1),
        "<\n".to_owned(),
        subagent_ended("toolu_a", "a1"),
        format!("> {asks_again}\n<\n"),
    ]);
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = held(&harness, &scenario).await;

    client
        .answer_permission(task, "hook-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    let (_, prompt) = until_asked(&mut subscription, "perm-1").await;

    assert_eq!(prompt.tool, "Bash");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hook_of_a_subagent_that_comes_after_the_stop_ended_it_raises_no_card() {
    let scenario = format!(
        "<\n{INIT}\n{}{}{RESULT}\n{}<\n<\n{ACKNOWLEDGED}{}{}<\n",
        subagent_starts("toolu_a", "a1"),
        subagent_launched("toolu_a", "a1"),
        from_a1(1),
        subagent_ended("toolu_a", "a1"),
        from_a1(2),
    );
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = held(&harness, &scenario).await;

    client.interrupt(task).await.unwrap();
    answered(&harness, "hook-2").await;

    let updates = updates_until(&mut subscription, |update| {
        ended(update, "hook-1", Resolution::Withdrawn)
    })
    .await;
    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert_eq!(hooked(&harness, 2), "deny");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_delete_offers_the_rest_of_the_task_only_while_the_mode_is_auto() {
    let delete = bash("rm -rf /tmp/concierge-x");
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Auto,
        &turn(&[hook(1, "Bash", &delete)]),
    )
    .await;
    let (_, in_auto) = until_asked(&mut subscription, "hook-1").await;
    assert!(in_auto.allow_for_task.is_some());

    client
        .set_approval_mode(task, ApprovalMode::Ask)
        .await
        .unwrap();
    let (_, in_ask) = until_asked(&mut subscription, "hook-1").await;

    assert_eq!(in_ask.allow_for_task, None);
    let refused = client
        .answer_permission(task, "hook-1", PermissionAnswer::AllowForTask)
        .await;
    assert!(
        matches!(&refused, Err(ClientError::Daemon(failure)) if failure.kind == FailureKind::InvalidRequest),
        "{refused:?}"
    );

    client
        .set_approval_mode(task, ApprovalMode::Auto)
        .await
        .unwrap();
    let (_, back) = until_asked(&mut subscription, "hook-1").await;
    assert!(back.allow_for_task.is_some());
}
